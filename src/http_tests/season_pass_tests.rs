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
    let person = sqlx::query_as("UPDATE staff SET is_admin = true, first_name = 'Admin', last_name = 'User' WHERE id = $1 RETURNING *")
        .bind(person.id)
        .fetch_one(&state.db)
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
    let (parent, _) = member(&state, "parent-personal@example.org").await?;
    let child_id: uuid::Uuid = sqlx::query_scalar("INSERT INTO staff (first_name, last_name, email, comment) VALUES ('Child', 'Member', 'child-personal@example.org', '') RETURNING id")
        .fetch_one(&state.db).await?;
    let app = build_router(state.clone());
    campaign(&app, &cookie, get_current_season()).await?;
    webhook(&app, order()).await;
    let passes = store::for_season(&state.db, get_current_season()).await?;
    assert_eq!(passes.len(), 2);
    let adult = passes.iter().find(|pass| pass.tariff == "adulte").unwrap();
    let child = passes.iter().find(|pass| pass.tariff == "enfant").unwrap();
    assert_eq!(adult.userid, Some(parent.id));
    assert_eq!(adult.email, "parent-personal@example.org");
    assert_eq!(child.userid, Some(child_id));
    assert_eq!(child.email, "child-personal@example.org");
    assert_eq!(child.promo.as_deref(), Some("STAFF2027"));
    assert!(!child.printed);
    assert_eq!(adult.latest_membership_season, Some(get_current_season()));
    assert_eq!(child.latest_membership_season, None);
    assert!(!database::has_current_membership(&state.db, child_id).await?);
    let people: i64 = sqlx::query_scalar("SELECT count(*) FROM staff")
        .fetch_one(&state.db)
        .await?;
    assert_eq!(people, 3);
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
        let parent_pass = passes.iter().find(|p| p.userid == Some(parent.id)).unwrap();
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
    assert!(rows.contains("class=\"tag is-light\" title=\"Bénéficiaire à identifier\">?"));
    assert!(rows.contains("Inscrit au planning cette saison"));
    assert!(rows.contains(">Oui</span>"));
    assert!(rows.contains("À rapprocher"));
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
    let cash: uuid::Uuid = sqlx::query_scalar("INSERT INTO cash (first_name, last_name, date, amount, payment_type) VALUES ('Manual', 'Cash', current_date, 20, 'membership') RETURNING id").fetch_one(&state.db).await?;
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
                    "first_name=Cash&last_name=Payment&date={}&amount=15&payment_method=cash&payment_type=gift",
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
    assert!(passes.iter().all(|pass| pass.userid.is_none()));
    assert!(
        passes
            .iter()
            .all(|saved| saved.purchased_at == pass.purchased_at)
    );
    let restored = store::review::get(&mut *state.db.acquire().await?, pass.id).await?;
    assert_eq!(restored.payer_email, "family@example.org");
    assert!(restored.review_reason.is_some());
    Ok(())
}

#[sqlx::test]
#[ignore = "requires DATABASE_URL pointing to PostgreSQL"]
async fn pass_import_keeps_incomplete_holders_and_skips_unpaid_items(
    pool: PgPool,
) -> anyhow::Result<()> {
    let state = pass_state(pool);
    let (_, cookie) = admin(&state).await?;
    let app = build_router(state.clone());
    let id = campaign(&app, &cookie, get_current_season()).await?;
    let mut broken = order();
    broken["items"][1]["user"]["firstName"] = Value::Null;
    let parsed = serde_json::from_value(broken)?;
    assert_eq!(store::sync_order(&state.db, id, &parsed).await?, 2);
    let passes = store::for_season(&state.db, get_current_season()).await?;
    assert_eq!(passes.len(), 2);
    assert!(passes.iter().all(|pass| pass.userid.is_none()));
    let child = passes.iter().find(|pass| pass.tariff == "enfant").unwrap();
    assert_eq!(child.first_name, "");
    assert_eq!(child.last_name, "Member");
    assert!(child.review_reason.as_deref().unwrap().contains("manquant"));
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

async fn resolve_recipient(app: &Router, cookie: &str, id: uuid::Uuid, body: Value) -> Response {
    app.clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/season-passes/{id}/recipient"))
                .header("cookie", cookie)
                .header("x-forwarded-prefix", "/powpow")
                .header("content-type", "application/x-www-form-urlencoded")
                .body(Body::from(
                    serde_urlencoded::to_string(body.as_object().unwrap()).unwrap(),
                ))
                .unwrap(),
        )
        .await
        .unwrap()
}

#[sqlx::test]
#[ignore = "requires DATABASE_URL pointing to PostgreSQL"]
async fn unresolved_passes_are_printable_and_resolution_preserves_printing(
    pool: PgPool,
) -> anyhow::Result<()> {
    let state = pass_state(pool);
    let (_, admin_cookie) = admin(&state).await?;
    let (cashier, cashier_cookie) = member(&state, "cashier@example.org").await?;
    let pole: uuid::Uuid = sqlx::query_scalar("INSERT INTO poles (name, slug, needs_validation, can_handle_cash) VALUES ('Caisse', 'caisse', false, true) RETURNING id")
        .fetch_one(&state.db).await?;
    database::add_role(&state.db, cashier.id, pole, false).await?;
    database::update_role(&state.db, cashier.id, pole, Some(true), None).await?;
    let app = build_router(state.clone());
    campaign(&app, &admin_cookie, get_current_season()).await?;
    webhook(&app, order()).await;
    let child = store::for_season(&state.db, get_current_season())
        .await?
        .into_iter()
        .find(|p| p.tariff == "enfant")
        .unwrap();
    assert_eq!(child.userid, None);
    assert_eq!(child.email, "");
    let body =
        response_text(request(&app, "GET", "/today", Some(&cashier_cookie), Value::Null).await)
            .await?;
    let row = body
        .split(&format!("data-pass-id=\"{}\"", child.id))
        .nth(1)
        .unwrap()
        .split("</tr>")
        .next()
        .unwrap();
    assert!(
        row.split_once('>')
            .unwrap()
            .1
            .starts_with("<td>Child Member ")
    );
    assert!(!row.contains("href="));
    assert!(!row.contains("disabled"));
    assert!(!row.contains(">Non</span>"));
    assert!(row.contains("À rapprocher"));
    let printed = format!("/api/season-passes/{}/printed", child.id);
    assert_eq!(
        request(
            &app,
            "POST",
            &printed,
            Some(&cashier_cookie),
            json!({"printed": true})
        )
        .await
        .status(),
        StatusCode::OK
    );
    let review = format!("/season-passes/{}/recipient", child.id);
    assert_eq!(
        request(&app, "GET", &review, Some(&cashier_cookie), Value::Null)
            .await
            .status(),
        StatusCode::FORBIDDEN
    );
    let create = json!({"action": "create", "expected_version": 0, "first_name": "Child", "last_name": "Member", "email": ""});
    assert_eq!(
        resolve_recipient(&app, &cashier_cookie, child.id, create.clone())
            .await
            .status(),
        StatusCode::FORBIDDEN
    );
    let response = resolve_recipient(&app, &admin_cookie, child.id, create.clone()).await;
    assert_eq!(
        response.status(),
        StatusCode::SEE_OTHER,
        "{}",
        response_text(response).await?
    );
    assert_eq!(
        resolve_recipient(&app, &admin_cookie, child.id, create)
            .await
            .status(),
        StatusCode::CONFLICT
    );
    webhook(&app, order()).await;
    let saved = store::for_season(&state.db, get_current_season())
        .await?
        .into_iter()
        .find(|p| p.id == child.id)
        .unwrap();
    let userid = saved.userid.unwrap();
    assert!(saved.printed);
    assert_eq!(saved.email, "");
    assert!(!database::has_current_membership(&state.db, userid).await?);
    let body = response_text(
        request(
            &app,
            "GET",
            "/api/season-passes",
            Some(&cashier_cookie),
            Value::Null,
        )
        .await,
    )
    .await?;
    assert!(body.contains(&format!("href=\"/person/{userid}\">Child Member</a>")));
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM staff WHERE first_name = 'Child'")
        .fetch_one(&state.db)
        .await?;
    assert_eq!(count, 1);
    Ok(())
}

#[sqlx::test]
#[ignore = "requires DATABASE_URL pointing to PostgreSQL"]
async fn pass_homonyms_show_previous_payers_and_existing_links_can_be_corrected(
    pool: PgPool,
) -> anyhow::Result<()> {
    let state = pass_state(pool);
    let (_, cookie) = admin(&state).await?;
    let (canonical, _) = member(&state, "personal@example.org").await?;
    let (duplicate, _) = member(&state, "family@example.org").await?;
    let app = build_router(state.clone());
    campaign(&app, &cookie, get_current_season()).await?;
    webhook(&app, order()).await;
    let pass = store::for_season(&state.db, get_current_season())
        .await?
        .into_iter()
        .find(|p| p.tariff == "adulte")
        .unwrap();
    assert_eq!(pass.userid, None);
    assert!(pass.review_reason.as_deref().unwrap().contains("Plusieurs"));
    sqlx::query("INSERT INTO memberships (helloasso_order_id, helloasso_item_id, payer_email, email, beneficiary_first_name, beneficiary_last_name, item_type, order_date) VALUES (700, 701, 'family@example.org', 'old-personal@example.org', 'Test', 'Member', 'Membership', now())")
        .execute(&state.db).await?;
    sqlx::query("INSERT INTO payments (staff, season, helloasso_item_id) VALUES ($1, $2, 701)")
        .bind(canonical.id)
        .bind(get_current_season() - 1)
        .execute(&state.db)
        .await?;
    let review = format!("/season-passes/{}/recipient", pass.id);
    let body =
        response_text(request(&app, "GET", &review, Some(&cookie), Value::Null).await).await?;
    for id in [canonical.id, duplicate.id] {
        assert!(body.contains(&format!("data-candidate-id=\"{id}\"")));
    }
    assert!(body.contains("Ce payeur a déjà payé pour cette personne"));
    assert!(body.contains("old-personal@example.org"));
    let create = json!({"action": "create", "expected_version": 0, "first_name": "test", "last_name": "MEMBER"});
    assert_eq!(
        resolve_recipient(&app, &cookie, pass.id, create)
            .await
            .status(),
        StatusCode::BAD_REQUEST
    );
    // Reproduce a legacy link to a duplicate, including a pass already printed.
    sqlx::query("UPDATE season_passes SET userid = $2, printed = true WHERE id = $1")
        .bind(pass.id)
        .bind(duplicate.id)
        .execute(&state.db)
        .await?;
    let link = json!({"action": "link", "expected_version": 0, "staff_id": canonical.id});
    let response = resolve_recipient(&app, &cookie, pass.id, link).await;
    assert_eq!(response.status(), StatusCode::SEE_OTHER);
    assert_eq!(
        response.headers()["location"],
        "/powpow/today#season-pass-recipients"
    );
    webhook(&app, order()).await;
    let saved = store::for_season(&state.db, get_current_season())
        .await?
        .into_iter()
        .find(|p| p.id == pass.id)
        .unwrap();
    assert_eq!(saved.userid, Some(canonical.id));
    assert!(saved.printed);
    assert_eq!(saved.email, "personal@example.org");
    assert_eq!(saved.review_reason, None);
    let payments: i64 = sqlx::query_scalar("SELECT count(*) FROM payments WHERE staff = $1")
        .bind(canonical.id)
        .fetch_one(&state.db)
        .await?;
    assert_eq!(payments, 2);
    let audit: String =
        sqlx::query_scalar("SELECT detail FROM audit WHERE operation = 'Rapprochement forfait'")
            .fetch_one(&state.db)
            .await?;
    assert!(audit.contains(&duplicate.id.to_string()));
    assert!(audit.contains(&canonical.id.to_string()));
    Ok(())
}

#[sqlx::test]
#[ignore = "requires DATABASE_URL pointing to PostgreSQL"]
async fn unresolved_passes_retry_without_guessing_the_payer_or_losing_printing(
    pool: PgPool,
) -> anyhow::Result<()> {
    let state = pass_state(pool);
    let (_, cookie) = admin(&state).await?;
    let (parent, _) = member(&state, "family@example.org").await?;
    let app = build_router(state.clone());
    campaign(&app, &cookie, get_current_season()).await?;
    let mut missing = order();
    missing["payer"]["firstName"] = "Test".into();
    missing["payer"]["lastName"] = "Member".into();
    missing["items"][0]["user"] = Value::Null;
    webhook(&app, missing.clone()).await;
    webhook(&app, missing).await;
    let passes = store::for_season(&state.db, get_current_season()).await?;
    assert_eq!(passes.len(), 2);
    assert!(passes.iter().all(|pass| pass.userid.is_none()));
    let adult = passes.iter().find(|p| p.tariff == "adulte").unwrap();
    assert_eq!(adult.first_name, "");
    assert_eq!(adult.last_name, "");
    let body =
        response_text(request(&app, "GET", "/today", Some(&cookie), Value::Null).await).await?;
    assert!(body.contains("Bénéficiaire non renseigné"));
    let print = format!("/api/season-passes/{}/printed", adult.id);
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
        StatusCode::OK
    );
    webhook(&app, order()).await;
    let saved = store::for_season(&state.db, get_current_season())
        .await?
        .into_iter()
        .find(|p| p.id == adult.id)
        .unwrap();
    assert_eq!(saved.userid, Some(parent.id));
    assert!(saved.printed);
    let stale = json!({"action": "create", "expected_version": 0, "first_name": "Another", "last_name": "Person"});
    assert_eq!(
        resolve_recipient(&app, &cookie, adult.id, stale)
            .await
            .status(),
        StatusCode::CONFLICT
    );
    let child = passes.iter().find(|p| p.tariff == "enfant").unwrap();
    let child_id: uuid::Uuid = sqlx::query_scalar("INSERT INTO staff (first_name, last_name, email, comment) VALUES ('CHILD', 'member', 'child@example.org', '') RETURNING id").fetch_one(&state.db).await?;
    webhook(&app, order()).await;
    let saved = store::for_season(&state.db, get_current_season())
        .await?
        .into_iter()
        .find(|p| p.id == child.id)
        .unwrap();
    assert_eq!(saved.userid, Some(child_id));
    let people: i64 = sqlx::query_scalar("SELECT count(*) FROM staff")
        .fetch_one(&state.db)
        .await?;
    assert_eq!(people, 3);
    Ok(())
}

#[sqlx::test]
#[ignore = "requires DATABASE_URL pointing to PostgreSQL"]
async fn pass_name_variations_require_review_and_source_changes_invalidate_old_forms(
    pool: PgPool,
) -> anyhow::Result<()> {
    let state = pass_state(pool);
    let (_, cookie) = admin(&state).await?;
    let person: uuid::Uuid = sqlx::query_scalar("INSERT INTO staff (first_name, last_name, email, comment) VALUES ('Anaïs', 'Bestel', 'personal@example.org', '') RETURNING id").fetch_one(&state.db).await?;
    let app = build_router(state.clone());
    campaign(&app, &cookie, get_current_season()).await?;
    let mut incoming = order();
    incoming["items"][1]["user"] = json!({"firstName": "Anaïs", "lastName": "Bestel Pauget"});
    webhook(&app, incoming.clone()).await;
    let pass = store::for_season(&state.db, get_current_season())
        .await?
        .into_iter()
        .find(|p| p.tariff == "enfant")
        .unwrap();
    assert_eq!(pass.userid, None);
    let review = format!("/season-passes/{}/recipient", pass.id);
    let body =
        response_text(request(&app, "GET", &review, Some(&cookie), Value::Null).await).await?;
    assert!(body.contains("Anaïs Bestel Pauget"));
    assert!(body.contains(&format!("data-candidate-id=\"{person}\"")));
    incoming["payer"]["email"] = "another-payer@example.org".into();
    webhook(&app, incoming.clone()).await;
    let mut link = json!({"action": "link", "expected_version": 0, "staff_id": person});
    assert_eq!(
        resolve_recipient(&app, &cookie, pass.id, link.clone())
            .await
            .status(),
        StatusCode::CONFLICT
    );
    link["expected_version"] = 1.into();
    assert_eq!(
        resolve_recipient(&app, &cookie, pass.id, link)
            .await
            .status(),
        StatusCode::SEE_OTHER
    );
    webhook(&app, incoming.clone()).await;
    let saved = store::for_season(&state.db, get_current_season())
        .await?
        .into_iter()
        .find(|p| p.id == pass.id)
        .unwrap();
    assert_eq!(saved.userid, Some(person));
    assert_eq!(saved.last_name, "Bestel");
    incoming["items"][1]["state"] = "Canceled".into();
    webhook(&app, incoming).await;
    let link = json!({"action": "link", "expected_version": 2, "staff_id": person});
    assert_eq!(
        resolve_recipient(&app, &cookie, pass.id, link)
            .await
            .status(),
        StatusCode::NOT_FOUND
    );
    Ok(())
}

#[sqlx::test]
#[ignore = "requires DATABASE_URL pointing to PostgreSQL"]
async fn pass_migration_retains_legacy_links_printing_and_submitted_names(
    pool: PgPool,
) -> anyhow::Result<()> {
    let state = pass_state(pool);
    let (person, cookie) = admin(&state).await?;
    let app = build_router(state.clone());
    let campaign = campaign(&app, &cookie, get_current_season()).await?;
    sqlx::query("INSERT INTO users (email, first_name, last_name) VALUES ('family@example.org', 'Payer', 'Family')").execute(&state.db).await?;
    sqlx::query("INSERT INTO memberships (helloasso_order_id, helloasso_item_id, payer_email, beneficiary_first_name, beneficiary_last_name, email) VALUES (800, 801, 'family@example.org', 'Submitted', 'Name', 'recipient@example.org')").execute(&state.db).await?;
    let pass: uuid::Uuid = sqlx::query_scalar("INSERT INTO season_passes (userid, campaign_id, helloasso_item_id, season, tariff, printed) VALUES ($1, $2, 801, $3, 'libre', true) RETURNING id")
        .bind(person.id).bind(campaign).bind(get_current_season()).fetch_one(&state.db).await?;
    let missing_source: uuid::Uuid = sqlx::query_scalar("INSERT INTO season_passes (userid, campaign_id, helloasso_item_id, season, tariff) VALUES ($1, $2, 802, $3, 'libre') RETURNING id")
        .bind(person.id).bind(campaign).bind(get_current_season()).fetch_one(&state.db).await?;
    sqlx::raw_sql("ALTER TABLE season_passes ALTER COLUMN userid SET NOT NULL,
        DROP COLUMN helloasso_order_id, DROP COLUMN recipient_first_name, DROP COLUMN recipient_last_name,
        DROP COLUMN recipient_email, DROP COLUMN payer_first_name, DROP COLUMN payer_last_name,
        DROP COLUMN payer_email, DROP COLUMN review_reason, DROP COLUMN recipient_version")
        .execute(&state.db).await?;
    sqlx::raw_sql(include_str!(
        "../../migrations/055_unresolved_season_passes.sql"
    ))
    .execute(&state.db)
    .await?;
    let migrated = store::review::get(&mut *state.db.acquire().await?, pass).await?;
    assert_eq!(migrated.userid, Some(person.id));
    assert!(migrated.printed);
    assert_eq!(migrated.recipient_first_name, "Submitted");
    assert_eq!(migrated.recipient_last_name, "Name");
    assert_eq!(migrated.recipient_email, "recipient@example.org");
    assert_eq!(migrated.payer_first_name, "Payer");
    assert_eq!(migrated.payer_last_name, "Family");
    assert_eq!(migrated.payer_email, "family@example.org");
    let fallback = store::review::get(&mut *state.db.acquire().await?, missing_source).await?;
    assert_eq!(fallback.recipient_first_name, person.first_name);
    assert_eq!(fallback.recipient_last_name, person.last_name);
    sqlx::query("UPDATE memberships SET order_date = '2026-12-15 17:56:00+01' WHERE helloasso_item_id = 801")
        .execute(&state.db).await?;
    sqlx::query("ALTER TABLE season_passes DROP COLUMN purchased_at")
        .execute(&state.db)
        .await?;
    sqlx::raw_sql(include_str!(
        "../../migrations/056_season_pass_purchase_date.sql"
    ))
    .execute(&state.db)
    .await?;
    let (purchased_at, printed, userid): (
        Option<chrono::DateTime<chrono::Utc>>,
        bool,
        Option<uuid::Uuid>,
    ) = sqlx::query_as("SELECT purchased_at, printed, userid FROM season_passes WHERE id = $1")
        .bind(pass)
        .fetch_one(&state.db)
        .await?;
    assert_eq!(purchased_at, Some("2026-12-15T16:56:00Z".parse()?));
    assert!(printed);
    assert_eq!(userid, Some(person.id));
    let fallback: Option<chrono::DateTime<chrono::Utc>> =
        sqlx::query_scalar("SELECT purchased_at FROM season_passes WHERE id = $1")
            .bind(missing_source)
            .fetch_one(&state.db)
            .await?;
    assert_eq!(fallback, None);
    Ok(())
}

#[sqlx::test]
#[ignore = "requires DATABASE_URL pointing to PostgreSQL"]
async fn pass_purchase_times_sort_oldest_first_within_printing_groups(
    pool: PgPool,
) -> anyhow::Result<()> {
    let state = pass_state(pool);
    let (_, cookie) = admin(&state).await?;
    let app = build_router(state.clone());
    let campaign = campaign(&app, &cookie, get_current_season()).await?;
    for (id, date, name, printed) in [
        (901, "2026-12-16T08:00:00Z", "Alpha", false),
        (902, "2026-12-16T08:01:00Z", "Zulu", false),
        (903, "2026-12-16T08:02:00Z", "Bravo", true),
        (904, "2026-12-16T07:59:00Z", "Zeta", true),
    ] {
        let mut incoming = order();
        incoming["id"] = id.into();
        incoming["date"] = date.into();
        incoming["items"] = json!([{"id": id, "name": "libre", "type": "Registration", "state": "Processed", "amount": 4000,
            "user": {"firstName": "Pass", "lastName": name}}]);
        webhook(&app, incoming.clone()).await;
        sqlx::query("UPDATE season_passes SET printed = $2 WHERE helloasso_item_id = $1")
            .bind(id)
            .bind(printed)
            .execute(&state.db)
            .await?;
        webhook(&app, incoming).await;
    }
    sqlx::query("INSERT INTO season_passes (campaign_id, helloasso_item_id, season, tariff, recipient_first_name, recipient_last_name) VALUES ($1, 905, $2, 'libre', 'Pass', 'Unknown')")
        .bind(campaign).bind(get_current_season()).execute(&state.db).await?;
    let passes = store::for_season(&state.db, get_current_season()).await?;
    assert_eq!(
        passes
            .iter()
            .map(|p| p.last_name.as_str())
            .collect::<Vec<_>>(),
        ["Alpha", "Zulu", "Unknown", "Zeta", "Bravo"]
    );
    let purchased_at: chrono::DateTime<chrono::Utc> = "2026-12-16T08:01:00Z".parse()?;
    assert_eq!(passes[1].purchased_at, Some(purchased_at));
    assert_eq!(passes[2].purchased_at, None);
    for path in ["/today", "/api/season-passes"] {
        let body =
            response_text(request(&app, "GET", path, Some(&cookie), Value::Null).await).await?;
        let positions = passes
            .iter()
            .map(|p| body.find(&format!("data-pass-id=\"{}\"", p.id)).unwrap())
            .collect::<Vec<_>>();
        assert!(positions.windows(2).all(|pair| pair[0] < pair[1]));
        assert!(body.contains("Date d'achat"));
        assert!(body.contains(&format!(
            "data-purchased-at=\"{}\"",
            purchased_at.timestamp_millis()
        )));
        assert!(body.contains(&format!(
                "<time datetime=\"{}\">{}",
                purchased_at.to_rfc3339(),
                purchased_at
                    .with_timezone(&chrono::Local)
                    .format("%d/%m/%Y %H:%M")
            )));
    }
    let zeta = passes.iter().find(|pass| pass.last_name == "Zeta").unwrap();
    let endpoint = format!("/api/season-passes/{}/printed", zeta.id);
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
        StatusCode::OK
    );
    let passes = store::for_season(&state.db, get_current_season()).await?;
    assert_eq!(
        passes
            .iter()
            .map(|p| p.last_name.as_str())
            .collect::<Vec<_>>(),
        ["Zeta", "Alpha", "Zulu", "Unknown", "Bravo"]
    );
    Ok(())
}
