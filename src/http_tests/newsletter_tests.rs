use super::{
    mail_resends_tests::{admin, submit},
    *,
};
use mails::newsletter::Audience;

#[sqlx::test]
#[ignore = "requires DATABASE_URL pointing to PostgreSQL"]
async fn newsletter_draft_is_shared_reviewable_and_never_queues_mail(
    pool: PgPool,
) -> anyhow::Result<()> {
    let state = state(pool);
    let (_, author) = admin(&state).await?;
    let (reviewer, reviewer_cookie) = member(&state, "reviewer@example.org").await?;
    sqlx::query("UPDATE staff SET is_admin = true WHERE id = $1")
        .bind(reviewer.id)
        .execute(&state.db)
        .await?;
    let (_, regular) = member(&state, "regular@example.org").await?;
    let app = build_router(state.clone());
    for (cookie, page_status, api_status) in [
        (None, StatusCode::SEE_OTHER, StatusCode::UNAUTHORIZED),
        (
            Some(regular.as_str()),
            StatusCode::FORBIDDEN,
            StatusCode::FORBIDDEN,
        ),
    ] {
        assert_eq!(
            request(
                &app,
                "GET",
                "/mails/newsletter",
                cookie,
                serde_json::Value::Null
            )
            .await
            .status(),
            page_status
        );
        for action in [
            "save",
            "send_everyone",
            "send_members",
            "send_current_members",
            "send_planned_members",
        ] {
            assert_eq!(
                submit(
                    &app,
                    cookie,
                    "newsletter",
                    action,
                    uuid::Uuid::new_v4(),
                    "Test",
                    "Texte"
                )
                .await?
                .status(),
                page_status
            );
        }
        assert_eq!(
            request(
                &app,
                "POST",
                "/api/mails/newsletter/preview",
                cookie,
                serde_json::json!({"subject":"Test", "body":"Texte"})
            )
            .await
            .status(),
            api_status
        );
    }
    let listing = response_text(
        request(
            &app,
            "GET",
            "/mails",
            Some(&author),
            serde_json::Value::Null,
        )
        .await,
    )
    .await?;
    assert!(
        listing.find("href=\"/mails/newsletter\"").unwrap()
            < listing.find("href=\"/mails/login\"").unwrap()
    );
    assert!(listing.contains("box notification is-info is-light"));
    let response = submit(
        &app,
        Some(&author),
        "newsletter",
        "save",
        uuid::Uuid::new_v4(),
        "Brouillon à relire",
        "Bonjour **{{first_name}}** {{last_name}} !",
    )
    .await?;
    assert_eq!(response.status(), StatusCode::SEE_OTHER);
    assert_eq!(
        response.headers()["location"],
        "/powpow/mails/newsletter?saved=true"
    );
    let page = response_text(
        request(
            &app,
            "GET",
            "/mails/newsletter?saved=true",
            Some(&reviewer_cookie),
            serde_json::Value::Null,
        )
        .await,
    )
    .await?;
    assert!(page.contains("Brouillon à relire"));
    assert!(page.contains("Bonjour **{{first_name}}** {{last_name}} !"));
    assert!(page.contains("Enregistrer le brouillon"));
    assert!(page.contains("Brouillon enregistré."));
    for audience in Audience::ALL {
        assert!(page.contains(&format!("value=\"{}\"", audience.action())));
    }
    let preview = response_text(request(&app, "POST", "/api/mails/newsletter/preview", Some(&reviewer_cookie), serde_json::json!({"subject":"Pour {{first_name}}", "body":"Bonjour **{{first_name}}** {{last_name}} !"})).await).await?;
    assert!(preview.contains("Pour Camille"));
    assert!(preview.contains("<strong>Camille</strong> Martin"));
    submit(
        &app,
        Some(&reviewer_cookie),
        "newsletter",
        "save",
        uuid::Uuid::new_v4(),
        "Relu par un autre administrateur",
        "Message relu",
    )
    .await?;
    let saved = database::mails::get(&state.db, "newsletter").await?;
    assert_eq!(saved.subject, "Relu par un autre administrateur");
    for (hook, action, body) in [
        ("newsletter", "save_and_resend", "Bonjour"),
        ("membership_paid", "send_everyone", "Bonjour"),
        ("newsletter", "send_members", "{{unknown}}"),
    ] {
        assert_eq!(
            submit(
                &app,
                Some(&author),
                hook,
                action,
                uuid::Uuid::new_v4(),
                "Invalid",
                body
            )
            .await?
            .status(),
            StatusCode::BAD_REQUEST
        );
    }
    let encoded = serde_urlencoded::to_string([
        ("subject", "Missing ID"),
        ("body", "Text"),
        ("action", "send_everyone"),
    ])?;
    assert_eq!(
        app.clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/mails/newsletter")
                    .header("cookie", &author)
                    .header("content-type", "application/x-www-form-urlencoded")
                    .body(Body::from(encoded))?
            )
            .await?
            .status(),
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        database::mails::get(&state.db, "newsletter").await?.subject,
        saved.subject
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM mail_resends")
            .fetch_one(&state.db)
            .await?,
        0
    );
    assert!(!mails::resend::deliver_one(&state).await?);
    Ok(())
}

async fn person(
    state: &AppState,
    email: &str,
    first: &str,
    season: Option<i16>,
) -> anyhow::Result<uuid::Uuid> {
    let id: uuid::Uuid = sqlx::query_scalar("INSERT INTO staff (email, first_name, last_name, comment) VALUES ($1, $2, 'Martin', '') RETURNING id").bind(email).bind(first).fetch_one(&state.db).await?;
    if let Some(season) = season {
        let cash: uuid::Uuid = sqlx::query_scalar("INSERT INTO cash (email, first_name, last_name, date, amount, payment_type) VALUES ($1, $2, 'Martin', make_date($3::int - 1, 6, 1), 20, 'membership') RETURNING id").bind(email).bind(first).bind(i32::from(season)).fetch_one(&state.db).await?;
        sqlx::query("INSERT INTO payments (staff, season, cash_id) VALUES ($1, $2, $3)")
            .bind(id)
            .bind(season)
            .bind(cash)
            .execute(&state.db)
            .await?;
    }
    Ok(id)
}

#[sqlx::test]
#[ignore = "requires DATABASE_URL pointing to PostgreSQL"]
async fn newsletter_audiences_include_nonvolunteer_contacts_and_filter_memberships_and_planning(
    pool: PgPool,
) -> anyhow::Result<()> {
    let state = state(pool);
    let (_, cookie) = admin(&state).await?;
    let season = get_current_season();
    let former = person(&state, "former@example.org", "Former", Some(season - 1)).await?;
    person(&state, "future@example.org", "Future", Some(season + 1)).await?;
    let current = person(&state, "current@example.org", "Current", Some(season)).await?;
    let never = person(&state, "never@example.org", "Never", None).await?;
    let alice = person(&state, " FAMILY@example.org ", "Alice", Some(season)).await?;
    person(&state, "family@example.org", "Bob", Some(season)).await?;
    person(&state, "family@example.org", "Charlie", None).await?;
    person(&state, "bad-address", "Invalid", Some(season)).await?;
    person(&state, "", "Missing", Some(season)).await?;
    // Both ends of the current season count; several entries still send once.
    let pole: uuid::Uuid = sqlx::query_scalar(
        "INSERT INTO poles (name, slug, needs_validation) VALUES ('Newsletter', 'newsletter', false) RETURNING id",
    )
    .fetch_one(&state.db)
    .await?;
    for day in [
        chrono::NaiveDate::from_ymd_opt(i32::from(season) - 1, 6, 1).unwrap(),
        chrono::NaiveDate::from_ymd_opt(i32::from(season), 5, 31).unwrap(),
    ] {
        database::upsert_need(&state.db, pole, day, 4, 1, false).await?;
        let need = database::get_needs_for_day(&state.db, day).await?.remove(0);
        for id in [alice, former, never] {
            database::upsert_presence(&state.db, need.id, id, true, false).await?;
        }
    }
    // Current members need a presence, not merely a role.
    database::add_role(&state.db, current, pole, true).await?;
    for (email, payment_type, years_ago) in [
        ("cash@example.org", "membership", 0),
        ("old-cash@example.org", "membership", 1),
        ("cash-purchase@example.org", "gift", 0),
    ] {
        sqlx::query("INSERT INTO cash (email, first_name, last_name, date, amount, payment_type) VALUES ($1, 'Cash', 'Contact', make_date($2::int - 1, 6, 1), 20, $3)").bind(email).bind(i32::from(season) - years_ago).bind(payment_type).execute(&state.db).await?;
    }
    sqlx::query("INSERT INTO users (email, first_name, last_name) VALUES ('payer@example.org', 'Payer', 'Contact'), ('family@example.org', 'Alice', 'Martin')").execute(&state.db).await?;
    for (id, email, kind, status, date, amount) in [
        (
            901,
            Some("online@example.org"),
            "Membership",
            "Processed",
            Some(format!("{}-06-01", season - 1)),
            2000,
        ),
        (
            902,
            Some("old-online@example.org"),
            "Membership",
            "Processed",
            Some(format!("{}-05-31", season - 1)),
            2000,
        ),
        (
            903,
            Some("pending@example.org"),
            "Membership",
            "Registered",
            Some(format!("{}-06-01", season - 1)),
            2000,
        ),
        (
            904,
            Some("refunded@example.org"),
            "Membership",
            "Refunded",
            Some(format!("{}-06-01", season - 1)),
            2000,
        ),
        (
            905,
            Some("donor@example.org"),
            "Donation",
            "Processed",
            Some(format!("{}-06-01", season - 1)),
            2000,
        ),
        (
            906,
            Some("unknown-date@example.org"),
            "Membership",
            "Processed",
            None,
            2000,
        ),
        (
            907,
            None,
            "Membership",
            "Processed",
            Some(format!("{}-06-01", season - 1)),
            2000,
        ),
        (
            908,
            Some("free@example.org"),
            "Membership",
            "Processed",
            Some(format!("{}-06-01", season - 1)),
            0,
        ),
    ] {
        sqlx::query("INSERT INTO memberships (helloasso_item_id, helloasso_order_id, email, payer_email, item_type, source_state, order_date, amount) VALUES ($1, $1, $2, 'payer@example.org', $3, $4, $5::text::timestamptz, $6)").bind(id).bind(email).bind(kind).bind(status).bind(date).bind(amount).execute(&state.db).await?;
    }
    // Season passes can retain contacts independently of users/memberships.
    let campaign: uuid::Uuid = sqlx::query_scalar("INSERT INTO season_pass_campaigns (season, url, form_type, form_slug) VALUES ($1, 'https://example.org/pass', 'Event', 'pass') RETURNING id").bind(season - 1).fetch_one(&state.db).await?;
    sqlx::query("INSERT INTO season_passes (campaign_id, helloasso_item_id, season, tariff, recipient_email, recipient_first_name, payer_email, payer_first_name) VALUES ($1, 999, $2, 'Adulte', 'pass-holder@example.org', 'Holder', 'pass-buyer@example.org', 'Buyer')").bind(campaign).bind(season - 1).execute(&state.db).await?;
    let app = build_router(state.clone());
    let members = vec![
        "resend-admin@example.org",
        "former@example.org",
        "future@example.org",
        "current@example.org",
        "family@example.org",
        "cash@example.org",
        "old-cash@example.org",
        "online@example.org",
        "old-online@example.org",
        "unknown-date@example.org",
        "payer@example.org",
    ];
    let mut everyone = members.clone();
    everyone.extend([
        "never@example.org",
        "cash-purchase@example.org",
        "pending@example.org",
        "refunded@example.org",
        "donor@example.org",
        "free@example.org",
        "pass-holder@example.org",
        "pass-buyer@example.org",
    ]);
    for (audience, mut expected) in [
        (Audience::Everyone, everyone),
        (Audience::Members, members),
        (
            Audience::CurrentMembers,
            vec![
                "resend-admin@example.org",
                "future@example.org",
                "current@example.org",
                "family@example.org",
                "cash@example.org",
                "online@example.org",
                "payer@example.org",
            ],
        ),
        (Audience::PlannedMembers, vec!["family@example.org"]),
    ] {
        expected.sort_unstable();
        let id = uuid::Uuid::new_v4();
        assert_eq!(
            submit(
                &app,
                Some(&cookie),
                "newsletter",
                audience.action(),
                id,
                "Bonjour {{first_name}} {{last_name}}",
                "Actualités de {{entity}}"
            )
            .await?
            .status(),
            StatusCode::SEE_OTHER
        );
        let actual: Vec<String> = sqlx::query_scalar(
            "SELECT address FROM mail_resend_deliveries WHERE resend_id = $1 ORDER BY address",
        )
        .bind(id)
        .fetch_all(&state.db)
        .await?;
        assert_eq!(actual, expected, "{audience:?}");
        let status = database::mails::resends::status(&state.db, "newsletter", id)
            .await?
            .unwrap();
        assert_eq!(status.audience, Some(audience));
        assert_eq!(
            status.skipped,
            if audience == Audience::PlannedMembers {
                0
            } else {
                2
            }
        );
        let subject: String = sqlx::query_scalar("SELECT subject FROM mail_resend_deliveries WHERE resend_id = $1 AND address = 'family@example.org'").bind(id).fetch_one(&state.db).await?;
        assert_eq!(
            subject,
            match audience {
                Audience::Everyone => "Bonjour Alice et Bob et Charlie Martin",
                Audience::PlannedMembers => "Bonjour Alice Martin",
                _ => "Bonjour Alice et Bob Martin",
            }
        );
    }
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM membership_mail_deliveries")
            .fetch_one(&state.db)
            .await?,
        0
    );
    Ok(())
}

#[sqlx::test]
#[ignore = "requires DATABASE_URL pointing to PostgreSQL"]
async fn newsletter_planned_members_require_presence_in_the_current_season(
    pool: PgPool,
) -> anyhow::Result<()> {
    let state = state(pool);
    let (_, cookie) = admin(&state).await?;
    let season = get_current_season();
    let start = chrono::NaiveDate::from_ymd_opt(i32::from(season) - 1, 6, 1).unwrap();
    let end = chrono::NaiveDate::from_ymd_opt(i32::from(season), 5, 31).unwrap();
    let pole: uuid::Uuid = sqlx::query_scalar("INSERT INTO poles (name, slug, needs_validation) VALUES ('Saison newsletter', 'newsletter-season', false) RETURNING id").fetch_one(&state.db).await?;
    for (email, membership, day) in [
        (
            "previous-planning@example.org",
            Some(season),
            start.pred_opt().unwrap(),
        ),
        ("first-day@example.org", Some(season), start),
        ("last-day@example.org", Some(season), end),
        (
            "next-planning@example.org",
            Some(season),
            end.succ_opt().unwrap(),
        ),
        ("expired-membership@example.org", Some(season - 1), start),
        ("no-membership@example.org", None, start),
        ("future-membership@example.org", Some(season + 1), start),
    ] {
        let id = person(&state, email, "Planning", membership).await?;
        database::upsert_need(&state.db, pole, day, 4, 1, false).await?;
        let need = database::get_needs_for_day(&state.db, day).await?.remove(0);
        database::upsert_presence(&state.db, need.id, id, false, true).await?;
    }
    let app = build_router(state.clone());
    let id = uuid::Uuid::new_v4();
    assert_eq!(
        submit(
            &app,
            Some(&cookie),
            "newsletter",
            "send_planned_members",
            id,
            "Saison actuelle",
            "Bonjour {{name}}"
        )
        .await?
        .status(),
        StatusCode::SEE_OTHER
    );
    let recipients: Vec<String> = sqlx::query_scalar(
        "SELECT address FROM mail_resend_deliveries WHERE resend_id = $1 ORDER BY address",
    )
    .bind(id)
    .fetch_all(&state.db)
    .await?;
    assert_eq!(
        recipients,
        [
            "first-day@example.org",
            "future-membership@example.org",
            "last-day@example.org"
        ]
    );
    Ok(())
}

#[sqlx::test]
#[ignore = "requires DATABASE_URL pointing to PostgreSQL"]
async fn newsletter_sends_once_freezes_messages_and_preserves_audience_on_retry_and_backup(
    pool: PgPool,
) -> anyhow::Result<()> {
    let state = state(pool);
    let (_, cookie) = admin(&state).await?;
    let app = build_router(state.clone());
    let id = uuid::Uuid::new_v4();
    let (first, duplicate) = tokio::join!(
        submit(
            &app,
            Some(&cookie),
            "newsletter",
            "send_everyone",
            id,
            "Édition {{first_name}}",
            "Bonjour **{{name}}**"
        ),
        submit(
            &app,
            Some(&cookie),
            "newsletter",
            "send_everyone",
            id,
            "Édition {{first_name}}",
            "Bonjour **{{name}}**"
        )
    );
    for response in [first?, duplicate?] {
        assert_eq!(response.status(), StatusCode::SEE_OTHER);
        assert_eq!(
            response.headers()["location"],
            format!("/powpow/mails/newsletter?resend={id}")
        );
    }
    submit(
        &app,
        Some(&cookie),
        "newsletter",
        "save",
        uuid::Uuid::new_v4(),
        "Prochaine édition",
        "À relire",
    )
    .await?;
    person(&state, "later@example.org", "Later", None).await?;
    // Reposting the old form, even with another audience, never creates a new send.
    submit(
        &app,
        Some(&cookie),
        "newsletter",
        "send_members",
        id,
        "Stale edition",
        "Old text",
    )
    .await?;
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM mail_resends")
            .fetch_one(&state.db)
            .await?,
        1
    );
    assert_eq!(
        database::mails::get(&state.db, "newsletter").await?.subject,
        "Prochaine édition"
    );
    let status = database::mails::resends::status(&state.db, "newsletter", id)
        .await?
        .unwrap();
    assert_eq!(
        (status.total, status.audience),
        (1, Some(Audience::Everyone))
    );
    assert!(mails::resend::deliver_one(&state).await?); // No SMTP: durable retry.
    assert!(!mails::resend::deliver_one(&state).await?);
    let mut tx = state.db.begin().await?;
    sqlx::query("UPDATE mail_resend_deliveries SET next_attempt_at = now()")
        .execute(&mut *tx)
        .await?;
    let delivery = database::mails::resends::next(&mut tx).await?.unwrap();
    assert_eq!(delivery.subject, "Édition Test");
    assert!(delivery.body.contains("<strong>Test Member</strong>"));
    database::mails::resends::finish(&mut tx, delivery.id, true).await?;
    tx.commit().await?;
    let page = response_text(
        request(
            &app,
            "GET",
            &format!("/mails/newsletter?resend={id}"),
            Some(&cookie),
            serde_json::Value::Null,
        )
        .await,
    )
    .await?;
    assert!(page.contains("1 email(s) : 1 envoyé(s)"));
    assert!(page.contains("Toutes les personnes connues"));
    assert!(!page.contains("value=\"send_everyone\""));
    assert!(page.contains("Revenir au brouillon"));
    let backup = database::backup_all_tables(&state.db).await?;
    database::restore_from_sql(&state.db, &backup).await?;
    assert!(!mails::resend::deliver_one(&state).await?);
    let status = database::mails::resends::status(&state.db, "newsletter", id)
        .await?
        .unwrap();
    assert_eq!(
        (status.total, status.sent, status.audience),
        (1, 1, Some(Audience::Everyone))
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM audit WHERE operation = 'Envoi newsletter'"
        )
        .fetch_one(&state.db)
        .await?,
        1
    );
    assert_eq!(
        database::mails::get(&state.db, "newsletter").await?.body,
        "À relire"
    );
    Ok(())
}
