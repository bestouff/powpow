use super::*;

pub(super) async fn admin(state: &AppState) -> anyhow::Result<(models::Staff, String)> {
    let (person, cookie) = member(state, "resend-admin@example.org").await?;
    sqlx::query("UPDATE staff SET is_admin = true WHERE id = $1")
        .bind(person.id)
        .execute(&state.db)
        .await?;
    Ok((
        database::get_staff_by_id(&state.db, person.id)
            .await?
            .unwrap(),
        cookie,
    ))
}

pub(super) async fn submit(
    app: &Router,
    cookie: Option<&str>,
    hook: &str,
    action: &str,
    id: uuid::Uuid,
    subject: &str,
    body: &str,
) -> anyhow::Result<Response> {
    let encoded = serde_urlencoded::to_string([
        ("subject", subject),
        ("body", body),
        ("action", action),
        ("resend_id", &id.to_string()),
    ])?;
    let mut request = Request::builder()
        .method("POST")
        .uri(format!("/mails/{hook}"))
        .header("content-type", "application/x-www-form-urlencoded")
        .header("x-forwarded-prefix", "/powpow");
    if let Some(cookie) = cookie {
        request = request.header("cookie", cookie);
    }
    Ok(app
        .clone()
        .oneshot(request.body(Body::from(encoded))?)
        .await?)
}

#[sqlx::test]
#[ignore = "requires DATABASE_URL pointing to PostgreSQL"]
async fn mail_resends_require_admin_supported_hooks_and_valid_templates(
    pool: PgPool,
) -> anyhow::Result<()> {
    let state = state(pool);
    let (_, cookie) = admin(&state).await?;
    let (_, ordinary) = member(&state, "resend-ordinary@example.org").await?;
    let app = build_router(state.clone());
    for (session, expected) in [
        (None, StatusCode::SEE_OTHER),
        (Some(ordinary.as_str()), StatusCode::FORBIDDEN),
    ] {
        assert_eq!(
            submit(
                &app,
                session,
                "membership_paid",
                "save_and_resend",
                uuid::Uuid::new_v4(),
                "Test",
                "Bonjour {{name}}"
            )
            .await?
            .status(),
            expected
        );
    }
    for hook in mails::HOOKS {
        let body = response_text(
            request(
                &app,
                "GET",
                &format!("/mails/{}", hook.id),
                Some(&cookie),
                serde_json::Value::Null,
            )
            .await,
        )
        .await?;
        assert!(body.contains("value=\"save\""));
        let applicable = matches!(
            hook.id,
            "membership_paid"
                | "admin_granted"
                | "god_granted"
                | "pole_validated"
                | "chief_granted"
                | "pole_request"
                | "import_review"
                | "weekly_digest"
        );
        assert_eq!(
            body.contains("value=\"save_and_resend\""),
            applicable,
            "{}",
            hook.id
        );
    }
    for (hook, body) in [
        ("login", "{{login_url}}"),
        ("admin_removed", "Bonjour"),
        ("membership_paid", "{{not_a_variable}}"),
    ] {
        let before = database::mails::get(&state.db, hook).await?;
        assert_eq!(
            submit(
                &app,
                Some(&cookie),
                hook,
                "save_and_resend",
                uuid::Uuid::new_v4(),
                "Should not save",
                body
            )
            .await?
            .status(),
            StatusCode::BAD_REQUEST
        );
        assert_eq!(
            database::mails::get(&state.db, hook).await?.body,
            before.body
        );
    }
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM mail_resends")
            .fetch_one(&state.db)
            .await?,
        0
    );
    Ok(())
}

#[sqlx::test]
#[ignore = "requires DATABASE_URL pointing to PostgreSQL"]
async fn mail_resends_paid_members_are_personalized_durable_and_idempotent(
    pool: PgPool,
) -> anyhow::Result<()> {
    let state = state(pool);
    let (_, cookie) = admin(&state).await?;
    let (alice, _) = member(&state, "family-resend@example.org").await?;
    let (bob, _) = member(&state, "family-resend@example.org").await?;
    for (person, first) in [(&alice, "Alice"), (&bob, "Bob")] {
        sqlx::query("UPDATE staff SET first_name = $2, last_name = 'Martin' WHERE id = $1")
            .bind(person.id)
            .bind(first)
            .execute(&state.db)
            .await?;
    }
    let (past, _) = member(&state, "past-resend@example.org").await?;
    let (future, _) = member(&state, "future-resend@example.org").await?;
    sqlx::query("UPDATE payments SET season = $2 WHERE staff = $1")
        .bind(past.id)
        .bind(get_current_season() - 1)
        .execute(&state.db)
        .await?;
    sqlx::query("UPDATE payments SET season = $2 WHERE staff = $1")
        .bind(future.id)
        .bind(get_current_season() + 1)
        .execute(&state.db)
        .await?;
    member(&state, "").await?;
    // Historical records in the current season and previously delivered receipts
    // remain eligible for an explicit resend.
    sqlx::query("UPDATE cash SET date = current_date - 30")
        .execute(&state.db)
        .await?;
    sqlx::query("INSERT INTO memberships (helloasso_item_id, helloasso_order_id, item_type, source_state, amount, order_date) VALUES (301, 301, 'Membership', 'Processed', 4200, now())").execute(&state.db).await?;
    sqlx::query("INSERT INTO payments (staff, season, helloasso_item_id) VALUES ($1, $2, 301)")
        .bind(alice.id)
        .bind(get_current_season())
        .execute(&state.db)
        .await?;
    for (index, kind, status, amount) in [
        (302, "Membership", "Registered", 2000),
        (303, "Membership", "Refunded", 2000),
        (304, "Donation", "Processed", 2000),
        (305, "Membership", "Processed", 0),
    ] {
        let (person, _) = member(&state, &format!("unpaid-{index}@example.org")).await?;
        sqlx::query("DELETE FROM payments WHERE staff = $1")
            .bind(person.id)
            .execute(&state.db)
            .await?;
        sqlx::query("INSERT INTO memberships (helloasso_item_id, helloasso_order_id, item_type, source_state, amount, order_date) VALUES ($1, $1, $2, $3, $4, now())").bind(index).bind(kind).bind(status).bind(amount).execute(&state.db).await?;
        sqlx::query("INSERT INTO payments (staff, season, helloasso_item_id) VALUES ($1, $2, $3)")
            .bind(person.id)
            .bind(get_current_season())
            .bind(index)
            .execute(&state.db)
            .await?;
    }
    mails::membership::enqueue(&state.db).await?;
    sqlx::query("INSERT INTO memberships (helloasso_item_id, helloasso_order_id, item_type, source_state, amount, order_date) VALUES (306, 306, 'Membership', 'Registered', 2000, now())").execute(&state.db).await?;
    sqlx::query("INSERT INTO payments (staff, season, helloasso_item_id) VALUES ($1, $2, 306)")
        .bind(alice.id)
        .bind(get_current_season())
        .execute(&state.db)
        .await?;
    sqlx::query(
        "UPDATE membership_mail_deliveries SET sent_at = now() WHERE source = 'online:301'",
    )
    .execute(&state.db)
    .await?;
    let delivered_before: chrono::DateTime<chrono::Utc> = sqlx::query_scalar(
        "SELECT sent_at FROM membership_mail_deliveries WHERE source = 'online:301'",
    )
    .fetch_one(&state.db)
    .await?;
    let app = build_router(state.clone());
    let id = uuid::Uuid::new_v4();
    let subject = "Merci {{first_name}} {{last_name}}";
    let body = "Bonjour {{first_name}},\n\n{{amount}} — {{payment_method}} — {{season}}\n\n[Votre fiche]({{profile_url}})";
    assert_eq!(
        submit(
            &app,
            Some(&cookie),
            "membership_paid",
            "save",
            id,
            subject,
            body
        )
        .await?
        .status(),
        StatusCode::SEE_OTHER
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM mail_resends")
            .fetch_one(&state.db)
            .await?,
        0
    );
    let (a, b) = tokio::join!(
        submit(
            &app,
            Some(&cookie),
            "membership_paid",
            "save_and_resend",
            id,
            subject,
            body
        ),
        submit(
            &app,
            Some(&cookie),
            "membership_paid",
            "save_and_resend",
            id,
            subject,
            body
        )
    );
    for response in [a?, b?] {
        assert_eq!(response.status(), StatusCode::SEE_OTHER);
        assert_eq!(
            response.headers()["location"],
            format!("/powpow/mails/membership_paid?resend={id}")
        );
    }
    let status = database::mails::resends::status(&state.db, "membership_paid", id)
        .await?
        .unwrap();
    assert_eq!((status.total, status.sent, status.skipped), (3, 0, 1));
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM mail_resends")
            .fetch_one(&state.db)
            .await?,
        1
    );
    let family: Vec<(String, String)> = sqlx::query_as("SELECT subject, body FROM mail_resend_deliveries WHERE address = 'family-resend@example.org' ORDER BY subject").fetch_all(&state.db).await?;
    assert_eq!(family.len(), 2);
    assert_eq!(family[0].0, "Merci Alice Martin");
    assert_eq!(family[1].0, "Merci Bob Martin");
    assert!(family[0].1.contains("42,00 € — HelloAsso"));
    assert!(family[1].1.contains("20,00 € — espèces"));
    for (mail, person) in family.iter().zip([alice.id, bob.id]) {
        assert!(
            mail.1
                .contains(&format!("https://station.example/powpow/person/{person}"))
        );
    }
    assert_eq!(
        sqlx::query_scalar::<_, chrono::DateTime<chrono::Utc>>(
            "SELECT sent_at FROM membership_mail_deliveries WHERE source = 'online:301'"
        )
        .fetch_one(&state.db)
        .await?,
        delivered_before
    );
    // An unpaid source attached to the same person is not covered by this resend.
    assert!(
        !sqlx::query_scalar::<_, bool>(
            "SELECT EXISTS(SELECT 1 FROM membership_mail_deliveries WHERE source = 'online:306')"
        )
        .fetch_one(&state.db)
        .await?
    );
    sqlx::query("UPDATE memberships SET source_state = 'Processed' WHERE helloasso_item_id = 306")
        .execute(&state.db)
        .await?;
    mails::membership::enqueue(&state.db).await?;
    assert!(
        !sqlx::query_scalar::<_, bool>(
            "SELECT suppressed FROM membership_mail_deliveries WHERE source = 'online:306'"
        )
        .fetch_one(&state.db)
        .await?
    );
    // Later edits and duplicate submissions must not change the frozen messages
    // or overwrite the new template with a previously submitted form.
    submit(
        &app,
        Some(&cookie),
        "membership_paid",
        "save",
        uuid::Uuid::new_v4(),
        "Next edition",
        "Nouveau texte",
    )
    .await?;
    submit(
        &app,
        Some(&cookie),
        "membership_paid",
        "save_and_resend",
        id,
        subject,
        body,
    )
    .await?;
    assert_eq!(
        database::mails::get(&state.db, "membership_paid")
            .await?
            .subject,
        "Next edition"
    );
    assert!(mails::resend::deliver_one(&state).await?); // SMTP deliberately unconfigured.
    let status = database::mails::resends::status(&state.db, "membership_paid", id)
        .await?
        .unwrap();
    assert_eq!((status.total, status.sent, status.retrying), (3, 0, 1));
    let page = response_text(
        request(
            &app,
            "GET",
            &format!("/mails/membership_paid?resend={id}"),
            Some(&cookie),
            serde_json::Value::Null,
        )
        .await,
    )
    .await?;
    assert!(page.contains("3 email(s) : 0 envoyé(s), 2 en attente, 1 à réessayer."));
    let backup = database::backup_all_tables(&state.db).await?;
    assert!(backup.contains("COPY mail_resends"));
    assert!(backup.contains("COPY mail_resend_deliveries"));
    database::restore_from_sql(&state.db, &backup).await?;
    assert_eq!(
        database::mails::resends::status(&state.db, "membership_paid", id)
            .await?
            .unwrap()
            .total,
        3
    );
    let frozen: String = sqlx::query_scalar(
        "SELECT body FROM mail_resend_deliveries WHERE subject = 'Merci Alice Martin'",
    )
    .fetch_one(&state.db)
    .await?;
    assert_eq!(frozen, family[0].1);
    Ok(())
}

#[sqlx::test]
#[ignore = "requires DATABASE_URL pointing to PostgreSQL"]
async fn mail_resends_follow_current_roles_and_admin_preferences(
    pool: PgPool,
) -> anyhow::Result<()> {
    let state = state(pool);
    let (admin, _) = admin(&state).await?;
    let (god, _) = member(&state, "god-resend@example.org").await?;
    sqlx::query("UPDATE staff SET is_admin = true, is_god = true, no_import_emails = true, no_weekly_emails = true WHERE id = $1").bind(god.id).execute(&state.db).await?;
    let (volunteer, _) = member(&state, "volunteer-resend@example.org").await?;
    let (pending, _) = member(&state, "pending-resend@example.org").await?;
    let mut poles = Vec::new();
    for name in ["Accueil", "Buvette"] {
        let pole: uuid::Uuid = sqlx::query_scalar(
            "INSERT INTO poles (name, slug, needs_validation) VALUES ($1, $1, true) RETURNING id",
        )
        .bind(name)
        .fetch_one(&state.db)
        .await?;
        database::add_role(&state.db, volunteer.id, pole, true).await?;
        database::add_role(&state.db, admin.id, pole, true).await?;
        database::update_role(&state.db, admin.id, pole, None, Some(true)).await?;
        poles.push(pole);
    }
    database::add_role(&state.db, pending.id, poles[0], false).await?;
    // Incomplete online identities must not block the entire weekly recap.
    sqlx::query("INSERT INTO memberships (helloasso_item_id, helloasso_order_id, item_type, source_state, amount, order_date) VALUES (401, 401, 'Membership', 'Processed', 2000, now())").execute(&state.db).await?;
    let unlinked: uuid::Uuid = sqlx::query_scalar("INSERT INTO cash (first_name, last_name, date, amount, payment_type) VALUES ('Ambigu', 'Exemple', current_date, 20, 'membership') RETURNING id").fetch_one(&state.db).await?;
    sqlx::query(
        "INSERT INTO auto_import_reviews (cash_id, reason) VALUES ($1, 'Identité <à vérifier>')",
    )
    .bind(unlinked)
    .execute(&state.db)
    .await?;
    for (hook, count) in [
        ("admin_granted", 2),
        ("god_granted", 1),
        ("pole_validated", 4),
        ("chief_granted", 2),
        ("pole_request", 1),
        ("import_review", 1),
        ("weekly_digest", 1),
    ] {
        let template = database::mails::get(&state.db, hook).await?;
        let id = uuid::Uuid::new_v4();
        mails::resend::save_and_queue(&state, &template, &admin, id).await?;
        let status = database::mails::resends::status(&state.db, hook, id)
            .await?
            .unwrap();
        assert_eq!(status.total, count, "{hook}");
        if matches!(hook, "pole_request" | "import_review" | "weekly_digest") {
            let address: String = sqlx::query_scalar(
                "SELECT address FROM mail_resend_deliveries WHERE resend_id = $1",
            )
            .bind(id)
            .fetch_one(&state.db)
            .await?;
            assert_eq!(address, admin.email);
        }
        if hook == "pole_validated" {
            let bodies: Vec<String> = sqlx::query_scalar("SELECT body FROM mail_resend_deliveries WHERE resend_id = $1 AND address = $2 ORDER BY body").bind(id).bind(&volunteer.email).fetch_all(&state.db).await?;
            assert_eq!(bodies.len(), 2);
            assert!(bodies.iter().any(|body| body.contains("Accueil")));
            assert!(bodies.iter().any(|body| body.contains("Buvette")));
        }
    }
    database::update_role(&state.db, admin.id, poles[0], None, Some(false)).await?;
    let id = uuid::Uuid::new_v4();
    let template = database::mails::get(&state.db, "chief_granted").await?;
    mails::resend::save_and_queue(&state, &template, &admin, id).await?;
    assert_eq!(
        database::mails::resends::status(&state.db, "chief_granted", id)
            .await?
            .unwrap()
            .total,
        1
    );
    Ok(())
}
