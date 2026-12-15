use super::*;
use database::season_passes as store;
use serde_json::{Value, json};

fn pass_state(pool: PgPool) -> AppState {
    let mut state = state(pool);
    state.config.helloasso_association_slug = "station".into();
    state.config.sync_token = "test-sync".into();
    state
        .sync_in_progress
        .store(true, std::sync::atomic::Ordering::SeqCst);
    state
}

async fn admin(state: &AppState) -> anyhow::Result<(models::Staff, String)> {
    let (person, cookie) = member(state, "admin@example.org").await?;
    sqlx::query("UPDATE staff SET is_admin = true WHERE id = $1")
        .bind(person.id)
        .execute(&state.db)
        .await?;
    Ok((person, cookie))
}

fn campaign_request(season: i16) -> Value {
    json!({"season": season, "url": "https://admin.helloasso.com/station/evenements/winter-pass/diffusion"})
}

async fn campaign(app: &Router, cookie: &str, season: i16) -> anyhow::Result<uuid::Uuid> {
    let response = request(
        app,
        "POST",
        "/api/season-pass-campaigns",
        Some(cookie),
        campaign_request(season),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let body: Value = serde_json::from_str(&response_text(response).await?)?;
    Ok(body["id"].as_str().unwrap().parse()?)
}

fn order() -> Value {
    json!({
        "id": 800, "formSlug": "winter-pass", "formType": "Event",
        "date": chrono::Utc::now(), "amount": {"total": 4000, "vat": 0},
        "payer": {"firstName": "Payer", "lastName": "Family", "email": "family@example.org"},
        "items": [
            {"id": 801, "name": "adulte", "type": "Registration", "state": "Processed", "amount": 4000,
             "discount": {"code": "STAFF2027"},
             "user": {"firstName": " test ", "lastName": "MEMBER", "email": "FAMILY@example.org"}},
            {"id": 802, "name": "enfant", "type": "Registration", "state": "Registered", "amount": 0,
             "discount": {"code": "STAFF2027"}, "user": {"firstName": "Child", "lastName": "Member"}},
            {"id": 803, "name": "Donation", "type": "Donation", "state": "Processed", "amount": 100}
        ]
    })
}

async fn webhook(app: &Router, order: Value) {
    assert_eq!(
        request(
            app,
            "POST",
            "/sync?token=test-sync",
            None,
            json!({"eventType": "Order", "data": order})
        )
        .await
        .status(),
        StatusCode::OK
    );
}

#[sqlx::test]
#[ignore = "requires DATABASE_URL pointing to PostgreSQL"]
async fn pass_imports_keep_family_identities_and_never_grant_membership(
    pool: PgPool,
) -> anyhow::Result<()> {
    let state = pass_state(pool);
    let (_, cookie) = admin(&state).await?;
    let (parent, _) = member(&state, "family@example.org").await?;
    let app = build_router(state.clone());
    campaign(&app, &cookie, get_current_season()).await?;
    webhook(&app, order()).await;
    let passes = store::for_season(&state.db, get_current_season()).await?;
    assert_eq!(passes.len(), 2);
    let adult = passes.iter().find(|pass| pass.tariff == "adulte").unwrap();
    let child = passes.iter().find(|pass| pass.tariff == "enfant").unwrap();
    assert_eq!(adult.userid, parent.id);
    assert_ne!(child.userid, parent.id);
    assert_eq!(child.email, "family@example.org");
    assert_eq!(child.promo.as_deref(), Some("STAFF2027"));
    assert!(!child.printed);
    assert_eq!(adult.latest_membership_season, Some(get_current_season()));
    assert_eq!(child.latest_membership_season, None);
    assert!(!database::has_current_membership(&state.db, child.userid).await?);
    assert_eq!(
        database::count_unimported_memberships(&state.db, get_current_season()).await?,
        0
    );
    let online =
        response_text(request(&app, "GET", "/online", Some(&cookie), Value::Null).await).await?;
    assert!(online.contains("Forfait saison"));
    assert!(!online.contains("href=\"/import/801\""));
    assert_eq!(
        request(&app, "GET", "/import/801", Some(&cookie), Value::Null)
            .await
            .status(),
        StatusCode::BAD_REQUEST
    );
    let endpoint = format!("/api/season-passes/{}/printed", child.id);
    assert_eq!(
        request(
            &app,
            "POST",
            &endpoint,
            Some(&cookie),
            json!({"printed": true})
        )
        .await
        .status(),
        StatusCode::OK
    );
    let mut updated = order();
    updated["items"][1]["name"] = "Forfait enfant — tarif solidaire (libre)".into();
    updated["items"][1]["discount"]["code"] = "OTHER".into();
    webhook(&app, updated.clone()).await;
    let saved = store::for_season(&state.db, get_current_season()).await?;
    assert_eq!(saved.len(), 2);
    let saved_child = saved.iter().find(|pass| pass.id == child.id).unwrap();
    assert!(saved_child.printed);
    assert_eq!(
        saved_child.tariff,
        "Forfait enfant — tarif solidaire (libre)"
    );
    assert_eq!(saved_child.promo.as_deref(), Some("OTHER"));
    updated["items"][1]["state"] = "Canceled".into();
    webhook(&app, updated).await;
    assert_eq!(
        store::for_season(&state.db, get_current_season())
            .await?
            .len(),
        1
    );
    assert_eq!(
        request(
            &app,
            "POST",
            &endpoint,
            Some(&cookie),
            json!({"printed": false})
        )
        .await
        .status(),
        StatusCode::NOT_FOUND
    );
    webhook(&app, order()).await;
    assert!(
        store::for_season(&state.db, get_current_season())
            .await?
            .iter()
            .find(|p| p.id == child.id)
            .unwrap()
            .printed
    );
    // Another ticketing campaign with the same tariff is not a season pass.
    let mut event = order();
    event["id"] = 850.into();
    event["formSlug"] = "station-party".into();
    event["items"] = json!([{"id": 851, "name": "adulte", "type": "Registration", "state": "Processed", "amount": 2000,
        "user": {"firstName": "Party", "lastName": "Guest", "email": "guest@example.org"}}]);
    webhook(&app, event).await;
    let unrelated: i64 =
        sqlx::query_scalar("SELECT count(*) FROM season_passes WHERE helloasso_item_id = 851")
            .fetch_one(&state.db)
            .await?;
    assert_eq!(unrelated, 0);
    // The same slug and tariff on a Membership form remain ordinary dues.
    let mut other = order();
    other["id"] = 900.into();
    other["formType"] = "Membership".into();
    other["items"] = json!([{"id": 901, "name": "adulte", "type": "Membership", "state": "Processed", "amount": 2000,
        "user": {"firstName": "Other", "lastName": "Volunteer", "email": "other@example.org"},
        "customFields": [{"id": 1, "name": "Adresse mail", "type": "TextInput", "answer": "other@example.org"}]}]);
    webhook(&app, other).await;
    let count: i64 =
        sqlx::query_scalar("SELECT count(*) FROM payments WHERE helloasso_item_id = 901")
            .fetch_one(&state.db)
            .await?;
    assert_eq!(count, 1);
    assert_eq!(
        store::for_season(&state.db, get_current_season())
            .await?
            .len(),
        2
    );
    Ok(())
}

#[sqlx::test]
#[ignore = "requires DATABASE_URL pointing to PostgreSQL"]
async fn live_pass_list_is_private_and_reflects_webhooks_and_printing(
    pool: PgPool,
) -> anyhow::Result<()> {
    let state = pass_state(pool);
    let (_, admin_cookie) = admin(&state).await?;
    let (viewer, viewer_cookie) = member(&state, "viewer@example.org").await?;
    let app = build_router(state.clone());
    let endpoint = "/api/season-passes";
    assert_eq!(
        request(&app, "GET", endpoint, None, Value::Null)
            .await
            .status(),
        StatusCode::UNAUTHORIZED
    );
    campaign(&app, &admin_cookie, get_current_season()).await?;
    let empty =
        response_text(request(&app, "GET", endpoint, Some(&viewer_cookie), Value::Null).await)
            .await?;
    assert!(empty.contains("Aucun forfait pour cette saison."));

    webhook(&app, order()).await;
    let response = request(&app, "GET", endpoint, Some(&viewer_cookie), Value::Null).await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()["cache-control"], "private, no-store");
    let body = response_text(response).await?;
    assert!(body.starts_with("<section"));
    assert!(body.contains("Child Member"));
    assert!(body.contains("class=\"tag is-danger\">Non"));
    assert!(body.contains("disabled"));

    let pass = store::for_season(&state.db, get_current_season())
        .await?
        .into_iter()
        .find(|p| p.tariff == "enfant")
        .unwrap();
    assert_eq!(
        request(
            &app,
            "POST",
            &format!("/api/season-passes/{}/printed", pass.id),
            Some(&admin_cookie),
            json!({"printed": true})
        )
        .await
        .status(),
        StatusCode::OK
    );
    let printed =
        response_text(request(&app, "GET", endpoint, Some(&admin_cookie), Value::Null).await)
            .await?;
    assert!(printed.contains(&format!(
        "class=\"season-pass-printed\" data-pass-id=\"{}\"",
        pass.id
    )));
    assert!(!printed.contains("disabled"));

    let mut canceled = order();
    canceled["items"][1]["state"] = "Canceled".into();
    webhook(&app, canceled).await;
    let body =
        response_text(request(&app, "GET", endpoint, Some(&viewer_cookie), Value::Null).await)
            .await?;
    assert!(!body.contains(&pass.id.to_string()));
    sqlx::query("DELETE FROM payments WHERE staff = $1")
        .bind(viewer.id)
        .execute(&state.db)
        .await?;
    assert_eq!(
        request(&app, "GET", endpoint, Some(&viewer_cookie), Value::Null)
            .await
            .status(),
        StatusCode::FORBIDDEN
    );
    Ok(())
}

#[sqlx::test]
#[ignore = "requires DATABASE_URL pointing to PostgreSQL"]
async fn pass_rows_show_latest_membership_and_season_bounded_planning(
    pool: PgPool,
) -> anyhow::Result<()> {
    let state = pass_state(pool);
    let (_, cookie) = admin(&state).await?;
    let (parent, _) = member(&state, "family@example.org").await?;
    let season = get_current_season();
    sqlx::query("UPDATE payments SET season = $2 WHERE staff = $1")
        .bind(parent.id)
        .bind(season - 1)
        .execute(&state.db)
        .await?;
    let app = build_router(state.clone());
    campaign(&app, &cookie, season).await?;
    webhook(&app, order()).await;
    let pole: uuid::Uuid = sqlx::query_scalar("INSERT INTO poles (name, slug, needs_validation) VALUES ('Planning test', 'planning-test', false) RETURNING id").fetch_one(&state.db).await?;
    let start = chrono::NaiveDate::from_ymd_opt(i32::from(season) - 1, 6, 1).unwrap();
    let end = chrono::NaiveDate::from_ymd_opt(i32::from(season), 5, 31).unwrap();
    for (date, first, second, expected) in [
        (start.pred_opt().unwrap(), true, false, false),
        (end.succ_opt().unwrap(), true, true, false),
        (start, false, false, false),
        (start, true, false, true),
        (end, false, true, true),
    ] {
        sqlx::query("DELETE FROM needs WHERE pole = $1")
            .bind(pole)
            .execute(&state.db)
            .await?;
        let need: uuid::Uuid = sqlx::query_scalar("INSERT INTO needs (day, pole, quantity, nightly) VALUES ($1, $2, 1, false) RETURNING id").bind(date).bind(pole).fetch_one(&state.db).await?;
        database::upsert_presence(&state.db, need, parent.id, first, second).await?;
        let passes = store::for_season(&state.db, season).await?;
        let parent_pass = passes.iter().find(|p| p.userid == parent.id).unwrap();
        assert_eq!(parent_pass.registered_this_season, expected, "{date}");
        assert_eq!(parent_pass.latest_membership_season, Some(season - 1));
    }
    let body =
        response_text(request(&app, "GET", "/today", Some(&cookie), Value::Null).await).await?;
    let rows = body.split("id=\"season-pass-recipients\"").nth(1).unwrap();
    assert!(rows.contains(&format!(
        "class=\"tag is-danger\" title=\"Dernière saison d'adhésion\">{}",
        season - 1
    )));
    assert!(rows.contains("class=\"tag is-light\" title=\"Dernière saison d'adhésion\">—"));
    assert!(rows.contains("Inscrit au planning cette saison"));
    assert!(rows.contains(">Oui</span>"));
    assert!(rows.contains(">Non</span>"));
    Ok(())
}

#[sqlx::test]
#[ignore = "requires DATABASE_URL pointing to PostgreSQL"]
async fn cash_permission_is_validated_scoped_and_revocable(pool: PgPool) -> anyhow::Result<()> {
    let state = pass_state(pool);
    let (_, admin_cookie) = admin(&state).await?;
    let (cashier, cookie) = member(&state, "cashier@example.org").await?;
    let (_, family_cookie) = member(&state, "cashier@example.org").await?;
    let app = build_router(state.clone());
    campaign(&app, &admin_cookie, get_current_season()).await?;
    webhook(&app, order()).await;
    let pass = store::for_season(&state.db, get_current_season())
        .await?
        .remove(0);
    let print = format!("/api/season-passes/{}/printed", pass.id);
    let payload = json!({"name": "Cashiers", "slug": "cashiers", "icon": "ticket", "needs_validation": true,
        "default_nightly": false, "can_handle_cash": true, "opening_day_typical_needed": 0, "opening_day_minimal_needed": 0});
    assert_eq!(
        request(
            &app,
            "POST",
            "/api/poles",
            Some(&admin_cookie),
            payload.clone()
        )
        .await
        .status(),
        StatusCode::OK
    );
    let pole = database::get_pole_by_slug(&state.db, "cashiers")
        .await?
        .unwrap();
    assert!(pole.permissions.can_handle_cash);
    database::add_role(&state.db, cashier.id, pole.id, false).await?;
    for (validated, expected) in [
        (false, StatusCode::FORBIDDEN),
        (true, StatusCode::OK),
        (false, StatusCode::FORBIDDEN),
    ] {
        database::update_role(&state.db, cashier.id, pole.id, Some(validated), None).await?;
        assert_eq!(
            request(&app, "GET", "/cash", Some(&cookie), Value::Null)
                .await
                .status(),
            expected
        );
        assert_eq!(
            request(
                &app,
                "POST",
                &print,
                Some(&cookie),
                json!({"printed": true})
            )
            .await
            .status(),
            expected
        );
        let today =
            response_text(request(&app, "GET", "/today", Some(&cookie), Value::Null).await).await?;
        let checkbox = today
            .split("class=\"season-pass-print\"")
            .nth(1)
            .unwrap()
            .split('>')
            .next()
            .unwrap();
        assert_eq!(checkbox.contains("disabled"), !validated);
    }
    database::update_role(&state.db, cashier.id, pole.id, Some(true), None).await?;
    for forbidden_cookie in [Some(family_cookie.as_str()), None] {
        assert_eq!(
            request(
                &app,
                "POST",
                &print,
                forbidden_cookie,
                json!({"printed": false})
            )
            .await
            .status(),
            if forbidden_cookie.is_some() {
                StatusCode::FORBIDDEN
            } else {
                StatusCode::UNAUTHORIZED
            }
        );
    }
    for path in [
        "/api/import/staff?source=online&id=801",
        "/import/801",
        "/settings",
    ] {
        assert_eq!(
            request(&app, "GET", path, Some(&cookie), Value::Null)
                .await
                .status(),
            StatusCode::FORBIDDEN
        );
    }
    assert_eq!(
        request(
            &app,
            "POST",
            "/api/season-pass-campaigns",
            Some(&cookie),
            campaign_request(get_current_season())
        )
        .await
        .status(),
        StatusCode::FORBIDDEN
    );
    let cash: uuid::Uuid = sqlx::query_scalar("INSERT INTO cash (first_name, last_name, date, amount, is_membership) VALUES ('Manual', 'Cash', current_date, 20, true) RETURNING id").fetch_one(&state.db).await?;
    for path in [
        format!("/cash-import/{cash}"),
        format!("/api/import/staff?source=cash&id={cash}"),
    ] {
        assert_eq!(
            request(&app, "GET", &path, Some(&cookie), Value::Null)
                .await
                .status(),
            StatusCode::OK
        );
    }
    let response = request(&app, "POST", &format!("/api/import/cash/{cash}"), Some(&cookie), json!({
        "action": "create", "fields": {"first_name": "Manual", "last_name": "Cash", "email": "manual@example.org"}
    })).await;
    assert_eq!(
        response.status(),
        StatusCode::OK,
        "{}",
        response_text(response).await?
    );
    assert!(
        database::get_staff_for_cash(&state.db, cash)
            .await?
            .is_some()
    );
    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/cash")
                .header("cookie", &cookie)
                .header("content-type", "application/x-www-form-urlencoded")
                .body(Body::from(format!(
                    "first_name=Cash&last_name=Payment&date={}&amount=15&payment_method=cash",
                    chrono::Local::now().date_naive()
                )))?,
        )
        .await?;
    assert_eq!(response.status(), StatusCode::SEE_OTHER);
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM cash WHERE first_name = 'Cash' AND last_name = 'Payment' AND amount = 15").fetch_one(&state.db).await?;
    assert_eq!(count, 1);
    let mut disabled = payload;
    disabled["can_handle_cash"] = false.into();
    assert_eq!(
        request(
            &app,
            "POST",
            &format!("/api/poles/{}", pole.id),
            Some(&admin_cookie),
            disabled
        )
        .await
        .status(),
        StatusCode::OK
    );
    assert_eq!(
        request(
            &app,
            "POST",
            &print,
            Some(&cookie),
            json!({"printed": false})
        )
        .await
        .status(),
        StatusCode::FORBIDDEN
    );
    sqlx::query("UPDATE poles SET can_handle_cash = true WHERE id = $1")
        .bind(pole.id)
        .execute(&state.db)
        .await?;
    sqlx::query("DELETE FROM payments WHERE staff = $1")
        .bind(cashier.id)
        .execute(&state.db)
        .await?;
    assert_eq!(
        request(
            &app,
            "POST",
            &print,
            Some(&cookie),
            json!({"printed": false})
        )
        .await
        .status(),
        StatusCode::FORBIDDEN
    );
    Ok(())
}

#[sqlx::test]
#[ignore = "requires DATABASE_URL pointing to PostgreSQL"]
async fn campaign_configuration_and_passes_survive_backup_restore(
    pool: PgPool,
) -> anyhow::Result<()> {
    let state = pass_state(pool);
    let (_, cookie) = admin(&state).await?;
    let app = build_router(state.clone());
    let id = campaign(&app, &cookie, get_current_season()).await?;
    let endpoint = format!("/api/season-pass-campaigns/{id}");
    let stored = store::campaigns(&state.db).await?.remove(0);
    assert_eq!(
        stored.url,
        "https://www.helloasso.com/associations/station/evenements/winter-pass"
    );
    assert_eq!(stored.form_type, "Event");
    assert_eq!(
        request(
            &app,
            "POST",
            "/api/season-pass-campaigns",
            Some(&cookie),
            campaign_request(get_current_season())
        )
        .await
        .status(),
        StatusCode::CONFLICT
    );
    let mut invalid = campaign_request(1999);
    assert_eq!(
        request(&app, "POST", &endpoint, Some(&cookie), invalid.clone())
            .await
            .status(),
        StatusCode::BAD_REQUEST
    );
    invalid["season"] = get_current_season().into();
    for url in [
        "https://www.helloasso.com/associations/other/evenements/winter-pass",
        "https://www.helloasso.com/associations/station/adhesions/winter-pass",
    ] {
        invalid["url"] = url.into();
        assert_eq!(
            request(&app, "POST", &endpoint, Some(&cookie), invalid.clone())
                .await
                .status(),
            StatusCode::BAD_REQUEST
        );
    }
    webhook(&app, order()).await;
    let pass = store::for_season(&state.db, get_current_season())
        .await?
        .remove(0);
    assert_eq!(
        request(
            &app,
            "POST",
            &format!("/api/season-passes/{}/printed", pass.id),
            Some(&cookie),
            json!({"printed": true})
        )
        .await
        .status(),
        StatusCode::OK
    );
    let response = request(&app, "DELETE", &endpoint, Some(&cookie), Value::Null).await;
    assert_eq!(
        response.status(),
        StatusCode::CONFLICT,
        "{}",
        response_text(response).await?
    );
    let mut moved = campaign_request(get_current_season());
    moved["url"] = "https://admin.helloasso.com/station/evenements/other-pass/diffusion".into();
    assert_eq!(
        request(&app, "POST", &endpoint, Some(&cookie), moved)
            .await
            .status(),
        StatusCode::CONFLICT
    );
    assert_eq!(
        request(
            &app,
            "POST",
            &endpoint,
            Some(&cookie),
            campaign_request(get_current_season() + 1)
        )
        .await
        .status(),
        StatusCode::OK
    );
    assert!(
        store::for_season(&state.db, get_current_season())
            .await?
            .is_empty()
    );
    let sql = "INSERT INTO season_pass_campaigns (season, url, form_type, form_slug) VALUES (2027, 'unused', 'Event', 'unused') RETURNING id";
    let unused: uuid::Uuid = sqlx::query_scalar(sql).fetch_one(&state.db).await?;
    assert_eq!(
        request(
            &app,
            "DELETE",
            &format!("/api/season-pass-campaigns/{unused}"),
            Some(&cookie),
            Value::Null
        )
        .await
        .status(),
        StatusCode::OK
    );
    let backup = database::backup_all_tables(&state.db).await?;
    database::restore_from_sql(&state.db, &backup).await?;
    assert_eq!(
        store::campaigns(&state.db).await?[0].season,
        get_current_season() + 1
    );
    let passes = store::for_season(&state.db, get_current_season() + 1).await?;
    assert_eq!(passes.len(), 2);
    assert!(passes.iter().find(|p| p.id == pass.id).unwrap().printed);
    Ok(())
}

#[sqlx::test]
#[ignore = "requires DATABASE_URL pointing to PostgreSQL"]
async fn pass_import_rolls_back_incomplete_holders_and_skips_unpaid_items(
    pool: PgPool,
) -> anyhow::Result<()> {
    let state = pass_state(pool);
    let (_, cookie) = admin(&state).await?;
    let app = build_router(state.clone());
    let id = campaign(&app, &cookie, get_current_season()).await?;
    let mut broken = order();
    broken["items"][1]["user"]["firstName"] = Value::Null;
    let parsed = serde_json::from_value(broken)?;
    assert!(store::sync_order(&state.db, id, &parsed).await.is_err());
    assert!(
        store::for_season(&state.db, get_current_season())
            .await?
            .is_empty()
    );
    let people: i64 =
        sqlx::query_scalar("SELECT count(*) FROM staff WHERE email = 'family@example.org'")
            .fetch_one(&state.db)
            .await?;
    assert_eq!(people, 0);
    let mut unpaid = order();
    unpaid["items"][0]["state"] = "Registered".into();
    unpaid["items"][1]["state"] = "Canceled".into();
    let parsed = serde_json::from_value(unpaid)?;
    assert_eq!(store::sync_order(&state.db, id, &parsed).await?, 0);
    assert!(
        store::for_season(&state.db, get_current_season())
            .await?
            .is_empty()
    );
    let mut missing = order();
    missing.as_object_mut().unwrap().remove("formSlug");
    webhook(&app, missing).await;
    let memberships: i64 = sqlx::query_scalar("SELECT count(*) FROM memberships")
        .fetch_one(&state.db)
        .await?;
    assert_eq!(memberships, 0);
    Ok(())
}
