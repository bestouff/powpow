use super::*;

#[sqlx::test(migrations = false)]
#[ignore = "requires DATABASE_URL pointing to PostgreSQL"]
async fn mails_activation_suppresses_existing_payments_but_keeps_future_confirmations(
    pool: PgPool,
) -> anyhow::Result<()> {
    sqlx::migrate::Migrator::with_migrations(
        sqlx::migrate!("./migrations")
            .iter()
            .filter(|migration| migration.version < 57)
            .cloned()
            .collect(),
    )
    .run(&pool)
    .await?;
    let state = state(pool);
    let person: uuid::Uuid = sqlx::query_scalar("INSERT INTO staff (first_name, last_name, email, comment) VALUES ('Test', 'Member', 'mail-activation@example.org', '') RETURNING id")
        .fetch_one(&state.db).await?;
    let cash: uuid::Uuid = sqlx::query_scalar("INSERT INTO cash (first_name, last_name, email, date, amount, is_membership) VALUES ('Test', 'Member', 'mail-activation@example.org', current_date, 20, true) RETURNING id")
        .fetch_one(&state.db).await?;
    database::link_cash_to_staff(&state.db, cash, person, get_current_season()).await?;
    for (id, status) in [(201, "Registered"), (202, "Processed")] {
        sqlx::query("INSERT INTO memberships (helloasso_item_id, helloasso_order_id, item_type, source_state, amount, order_date) VALUES ($1, $1, 'Membership', $2, 2000, now() - interval '1 month')")
            .bind(id).bind(status).execute(&state.db).await?;
        sqlx::query("INSERT INTO payments (staff, season, helloasso_item_id) VALUES ($1, $2, $3)")
            .bind(person)
            .bind(get_current_season())
            .bind(id)
            .execute(&state.db)
            .await?;
    }
    database::run_migrations(&state.db).await?;
    mails::membership::enqueue(&state.db).await?;
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM membership_mail_deliveries WHERE suppressed"
        )
        .fetch_one(&state.db)
        .await?,
        2
    );
    assert!(!mails::membership::deliver_one(&state).await?);
    sqlx::query(
        "UPDATE memberships SET source_state = 'Processed' WHERE helloasso_item_id IN (201, 202)",
    )
    .execute(&state.db)
    .await?;
    mails::membership::enqueue(&state.db).await?;
    let sources: Vec<String> =
        sqlx::query_scalar("SELECT source FROM membership_mail_deliveries WHERE NOT suppressed")
            .fetch_all(&state.db)
            .await?;
    assert_eq!(sources, vec!["online:201"]);
    Ok(())
}

#[sqlx::test]
#[ignore = "requires DATABASE_URL pointing to PostgreSQL"]
async fn mails_render_every_hook_and_escape_values(pool: PgPool) -> anyhow::Result<()> {
    let state = state(pool);
    let samples = mails::sample(&state);
    for hook in mails::HOOKS {
        let template = database::mails::get(&state.db, hook.id).await?;
        let rendered = mails::render(&template, &samples, &state.config.public_base_url)?;
        assert!(!rendered.html.contains("{{"), "{}", hook.id);
        assert!(rendered.subject.contains("Test"));
    }
    let names = mails::Template {
        hook: "membership_paid".into(),
        subject: "{{first_name}} {{last_name}}".into(),
        body: "Bonjour {{first_name}},\n\nNom : {{last_name}}\n\nIdentité : {{name}}".into(),
    };
    let values = samples.clone().recipient("Anne-Marie", "Le Gall");
    let rendered = mails::render(&names, &values, &state.config.public_base_url)?;
    assert_eq!(rendered.subject, "Anne-Marie Le Gall");
    assert!(rendered.html.contains("Bonjour Anne-Marie,"));
    assert!(rendered.html.contains("Nom : Le Gall"));
    let mut template = database::mails::get(&state.db, "login").await?;
    template.body = "Bonjour **{{name}}**\n\n[Connexion]({{login_url}})\n\n![Neige](/content-images/test)\n\n<script>alert(1)</script>\n\n[x](javascript:alert(1))".into();
    let values = samples
        .clone()
        .with("name", "<img src=x onerror=alert(1)> **x** {{entity}}")
        .with(
            "login_url",
            "https://station.example/powpow/person/id?token=a&other=b",
        );
    let mail = mails::render(&template, &values, &state.config.public_base_url)?;
    assert!(mail.html.contains("&lt;img"));
    assert!(mail.html.contains("**x** {{entity}}"));
    assert!(!mail.html.contains("<script"));
    assert!(!mail.html.contains("javascript:"));
    assert!(
        mail.html
            .contains("src=\"https://station.example/powpow/content-images/test\"")
    );
    assert!(
        mail.html
            .contains("href=\"https://station.example/powpow/person/id?token=a&amp;other=b\"")
    );
    for body in ["{{unknown}}", "{{name}}", "{{login_url", "{{login_url}} }}"] {
        template.body = body.into();
        assert!(mails::render(&template, &samples, &state.config.public_base_url).is_err());
    }
    template.body = "{{login_url}}".into();
    assert!(
        mails::render(
            &template,
            &samples.with("entity", "bad\r\nBcc: other@example.org"),
            &state.config.public_base_url
        )
        .is_err()
    );
    let mut contact = database::mails::get(&state.db, "contact").await?;
    contact.body = "Voici {{message}}".into();
    assert!(
        mails::render(
            &contact,
            &mails::sample(&state),
            &state.config.public_base_url
        )
        .is_err()
    );
    Ok(())
}

async fn save_draft(
    app: &Router,
    cookie: &str,
    subject: &str,
    body: &str,
) -> anyhow::Result<Response> {
    let encoded = serde_urlencoded::to_string([("subject", subject), ("body", body)])?;
    Ok(app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/mails/login")
                .header("cookie", cookie)
                .header("x-forwarded-prefix", "/powpow")
                .header("content-type", "application/x-www-form-urlencoded")
                .body(Body::from(encoded))?,
        )
        .await?)
}

#[sqlx::test]
#[ignore = "requires DATABASE_URL pointing to PostgreSQL"]
async fn mails_admin_edit_preview_permissions_and_backup(pool: PgPool) -> anyhow::Result<()> {
    let state = state(pool);
    let (admin, cookie) = member(&state, "mail-admin@example.org").await?;
    sqlx::query("UPDATE staff SET is_admin = true WHERE id = $1")
        .bind(admin.id)
        .execute(&state.db)
        .await?;
    let (regular, member_cookie) = member(&state, "mail-member@example.org").await?;
    let app = build_router(state.clone());
    for (session, expected_page, expected_api) in [
        (None, StatusCode::SEE_OTHER, StatusCode::UNAUTHORIZED),
        (
            Some(member_cookie.as_str()),
            StatusCode::FORBIDDEN,
            StatusCode::FORBIDDEN,
        ),
    ] {
        for path in ["/mails", "/mails/login"] {
            assert_eq!(
                request(&app, "GET", path, session, serde_json::Value::Null)
                    .await
                    .status(),
                expected_page
            );
        }
        assert_eq!(
            request(
                &app,
                "POST",
                "/api/mails/login/preview",
                session,
                serde_json::json!({"subject":"Test", "body":"{{login_url}}"})
            )
            .await
            .status(),
            expected_api
        );
    }
    assert_eq!(
        save_draft(&app, &member_cookie, "Denied", "{{login_url}}")
            .await?
            .status(),
        StatusCode::FORBIDDEN
    );
    let pole: uuid::Uuid = sqlx::query_scalar(
        "INSERT INTO poles (name, slug, needs_validation) VALUES ('Mail test', 'mail-test', false) RETURNING id",
    )
    .fetch_one(&state.db)
    .await?;
    database::add_role(&state.db, regular.id, pole, true).await?;
    database::update_role(&state.db, regular.id, pole, None, Some(true)).await?;
    assert_eq!(
        request(
            &app,
            "GET",
            "/mails",
            Some(&member_cookie),
            serde_json::Value::Null
        )
        .await
        .status(),
        StatusCode::FORBIDDEN
    );
    for (session, visible) in [(&cookie, true), (&member_cookie, false)] {
        let admin_page = response_text(
            request(
                &app,
                "GET",
                "/admin",
                Some(session),
                serde_json::Value::Null,
            )
            .await,
        )
        .await?;
        assert_eq!(admin_page.contains("href=\"/mails\""), visible);
    }
    let listing = response_text(
        request(
            &app,
            "GET",
            "/mails",
            Some(&cookie),
            serde_json::Value::Null,
        )
        .await,
    )
    .await?;
    for hook in mails::HOOKS {
        assert!(listing.contains(&format!("/mails/{}", hook.id)));
    }
    let editor = response_text(
        request(
            &app,
            "GET",
            "/mails/login",
            Some(&cookie),
            serde_json::Value::Null,
        )
        .await,
    )
    .await?;
    assert!(editor.contains("data-mail-hook=\"login\""));
    assert!(editor.contains("data-md-gallery"));
    let subject = "Votre accès à {{entity}}";
    let body = "Bienvenue {{name}} !\n\n[Entrer]({{login_url}})";
    let saved = save_draft(&app, &cookie, subject, body).await?;
    assert_eq!(saved.status(), StatusCode::SEE_OTHER);
    assert_eq!(saved.headers()["location"], "/powpow/mails");
    let preview = request(
        &app,
        "POST",
        "/api/mails/login/preview",
        Some(&cookie),
        serde_json::json!({"subject":subject, "body":body}),
    )
    .await;
    assert_eq!(preview.status(), StatusCode::OK);
    let preview: serde_json::Value = serde_json::from_str(&response_text(preview).await?)?;
    let stored = database::mails::get(&state.db, "login").await?;
    let actual = mails::render(
        &stored,
        &mails::sample(&state),
        &state.config.public_base_url,
    )?;
    assert_eq!(preview["subject"], actual.subject);
    assert_eq!(preview["html"], actual.html);
    assert_eq!(
        save_draft(&app, &cookie, "Broken", "No link")
            .await?
            .status(),
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        database::mails::get(&state.db, "login").await?.subject,
        subject
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM audit WHERE operation = 'Modification modèle email'"
        )
        .fetch_one(&state.db)
        .await?,
        1
    );
    mails::membership::enqueue(&state.db).await?;
    let backup = database::backup_all_tables(&state.db).await?;
    assert!(backup.contains("COPY mail_templates"));
    assert!(backup.contains("COPY membership_mail_deliveries"));
    database::restore_from_sql(&state.db, &backup).await?;
    assert_eq!(database::mails::get(&state.db, "login").await?.body, body);
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM membership_mail_deliveries")
            .fetch_one(&state.db)
            .await?,
        2
    );
    Ok(())
}

#[sqlx::test]
#[ignore = "requires DATABASE_URL pointing to PostgreSQL"]
async fn mails_membership_queue_handles_payments_replays_transitions_and_failures(
    pool: PgPool,
) -> anyhow::Result<()> {
    let state = state(pool);
    let (person, _) = member(&state, "membership-mail@example.org").await?;
    let cash: uuid::Uuid = sqlx::query_scalar("SELECT cash_id FROM payments WHERE staff = $1")
        .bind(person.id)
        .fetch_one(&state.db)
        .await?;
    sqlx::query("UPDATE cash SET payment_method = 'check' WHERE id = $1")
        .bind(cash)
        .execute(&state.db)
        .await?;
    for (id, provider, recent, amount) in [
        (101, "Processed", true, 2500),
        (102, "Registered", false, 2500),
        (103, "Processed", false, 2500),
        (104, "Canceled", true, 2500),
        (105, "Processed", true, 0),
    ] {
        sqlx::query("INSERT INTO memberships (helloasso_item_id, helloasso_order_id, item_type, source_state, amount, order_date) VALUES ($1, $1, 'Membership', $2, $3, CASE WHEN $4 THEN now() ELSE now() - interval '1 year' END)")
            .bind(id).bind(provider).bind(amount).bind(recent).execute(&state.db).await?;
        sqlx::query("INSERT INTO payments (staff, season, helloasso_item_id) VALUES ($1, $2, $3)")
            .bind(person.id)
            .bind(get_current_season())
            .bind(id)
            .execute(&state.db)
            .await?;
    }
    // Both import modes create payments; concurrent scanners must claim each source once.
    let (a, b) = tokio::join!(
        mails::membership::enqueue(&state.db),
        mails::membership::enqueue(&state.db)
    );
    a?;
    b?;
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM membership_mail_deliveries")
            .fetch_one(&state.db)
            .await?,
        2
    );
    // A previously unpaid old order becoming paid is new, even with an old order date.
    sqlx::query("UPDATE memberships SET source_state = 'Processed' WHERE helloasso_item_id = 102")
        .execute(&state.db)
        .await?;
    mails::membership::enqueue(&state.db).await?;
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM membership_mail_deliveries")
            .fetch_one(&state.db)
            .await?,
        3
    );
    // A transport failure keeps the record queued and defers the next attempt.
    assert!(mails::membership::deliver_one(&state).await?);
    assert_eq!(sqlx::query_scalar::<_, i64>("SELECT count(*) FROM membership_mail_deliveries WHERE attempts = 1 AND sent_at IS NULL AND next_attempt_at > now()").fetch_one(&state.db).await?, 1);
    sqlx::query("UPDATE membership_mail_deliveries SET sent_at = now()")
        .execute(&state.db)
        .await?;
    assert!(!mails::membership::deliver_one(&state).await?);
    let original: uuid::Uuid = sqlx::query_scalar("SELECT id FROM payments WHERE cash_id = $1")
        .bind(cash)
        .fetch_one(&state.db)
        .await?;
    database::delete_payment(&state.db, original).await?;
    database::link_cash_to_staff(&state.db, cash, person.id, get_current_season()).await?;
    mails::membership::enqueue(&state.db).await?;
    assert!(
        !mails::membership::deliver_one(&state).await?,
        "reimport must not resend a delivered source"
    );
    Ok(())
}
