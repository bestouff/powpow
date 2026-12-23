use super::*;

#[sqlx::test(migrations = false)]
#[ignore = "requires DATABASE_URL pointing to PostgreSQL"]
async fn cash_categories_preserve_legacy_payments_and_backups(pool: PgPool) -> Result<()> {
    let previous = sqlx::migrate::Migrator::with_migrations(
        sqlx::migrate!("./migrations")
            .iter()
            .filter(|migration| migration.version < 60)
            .cloned()
            .collect(),
    );
    previous.run(&pool).await?;
    let person = staff(&pool).await?;
    let membership: uuid::Uuid = sqlx::query_scalar(
        "INSERT INTO cash (first_name, last_name, date, amount, is_membership) VALUES ('t', 'Member', current_date, 20, true) RETURNING id",
    ).fetch_one(&pool).await?;
    let other: uuid::Uuid = sqlx::query_scalar(
        "INSERT INTO cash (first_name, last_name, phone, date, amount, is_membership, payment_method) VALUES ('f', 'Other', E'line\\ttab', current_date, 40, false, 'check') RETURNING id",
    ).fetch_one(&pool).await?;
    link_cash_to_staff(&pool, membership, person.id, crate::get_current_season()).await?;
    let legacy_backup = backup_all_tables(&pool).await?;
    sqlx::migrate::Migrator::with_migrations(
        sqlx::migrate!("./migrations")
            .iter()
            .filter(|migration| migration.version <= 60)
            .cloned()
            .collect(),
    )
    .run(&pool)
    .await?;
    let categorized_backup = backup_all_tables(&pool).await?;
    run_migrations(&pool).await?;
    let migrated = get_all_cash_payments(&pool).await?;
    let member = migrated.iter().find(|cash| cash.id == membership).unwrap();
    assert_eq!(member.payment_type, CashPaymentType::Membership);
    assert_eq!(member.first_name, "t");
    let gift = migrated
        .iter()
        .find(|cash| cash.id == other)
        .unwrap()
        .clone();
    assert_eq!(gift.payment_type, CashPaymentType::Gift);
    assert_eq!(gift.first_name, "f");
    assert_eq!(gift.phone.as_deref(), Some("line\ttab"));
    assert_eq!(gift.payment_method, "check");
    assert_eq!(
        get_staff_for_cash(&pool, membership).await?,
        Some(person.id)
    );
    for backup in [legacy_backup, categorized_backup] {
        restore_from_sql(&pool, &backup).await?;
        for cash in &migrated {
            let restored: Cash = sqlx::query_as("SELECT * FROM cash WHERE id = $1")
                .bind(cash.id)
                .fetch_one(&pool)
                .await?;
            assert_eq!(serde_json::to_value(restored)?, serde_json::to_value(cash)?);
        }
    }
    assert_eq!(
        get_staff_for_cash(&pool, membership).await?,
        Some(person.id)
    );
    for payment_type in [CashPaymentType::Gift, CashPaymentType::SeasonPass] {
        create_cash_payment(
            &pool,
            &NewCashPayment {
                first_name: "New",
                last_name: "Payment",
                email: None,
                phone: None,
                date: chrono::Local::now().date_naive(),
                amount: 40,
                payment_type,
                payment_method: "cash",
            },
        )
        .await?;
    }
    let snapshot: serde_json::Value =
        sqlx::query_scalar("SELECT jsonb_agg(c ORDER BY id) FROM cash c")
            .fetch_one(&pool)
            .await?;
    let backup = backup_all_tables(&pool).await?;
    restore_from_sql(&pool, &backup).await?;
    let restored: serde_json::Value =
        sqlx::query_scalar("SELECT jsonb_agg(c ORDER BY id) FROM cash c")
            .fetch_one(&pool)
            .await?;
    assert_eq!(restored, snapshot);
    assert_eq!(count_unimported_cash(&pool).await?, 0);
    for invalid in ["other", "invalid"] {
        assert!(
            sqlx::query("UPDATE cash SET payment_type = $2 WHERE id = $1")
                .bind(other)
                .bind(invalid)
                .execute(&pool)
                .await
                .is_err()
        );
    }
    let page = crate::templates::cash_list(&[(gift, None)], crate::get_current_season(), "/prefix")
        .into_string();
    assert!(page.contains(">Don</span>"));
    assert!(!page.contains(">Autre</span>"));
    assert!(!page.contains("/cash-import/"));
    Ok(())
}

#[sqlx::test]
#[ignore = "requires DATABASE_URL pointing to PostgreSQL"]
async fn imports_reject_out_of_range_seasons(pool: PgPool) -> Result<()> {
    let cash = create_cash_payment(
        &pool,
        &NewCashPayment {
            first_name: "Future",
            last_name: "Member",
            email: Some("future@example.org"),
            phone: None,
            date: chrono::NaiveDate::from_ymd_opt(32_767, 6, 1).unwrap(),
            amount: 20,
            payment_type: CashPaymentType::Membership,
            payment_method: "cash",
        },
    )
    .await?;
    sqlx::query("INSERT INTO memberships (helloasso_order_id, helloasso_item_id, beneficiary_first_name, beneficiary_last_name, email, item_type, amount, order_date, source_state) VALUES (1, 1, 'Future', 'Member', 'future@example.org', 'Membership', 2000, '32767-06-01 12:00:00+00', 'Processed')")
        .execute(&pool).await?;

    let mut connection = pool.acquire().await?;
    for source in [
        crate::auto_import::Source::Cash(cash.id),
        crate::auto_import::Source::HelloAsso(1),
    ] {
        assert!(matches!(
            manual_import::context(&mut connection, source).await,
            Err(manual_import::Error::Invalid(_))
        ));
    }
    let (_, records) = auto_import::load_catalog(&mut connection).await?;
    assert_eq!(records.len(), 2);
    assert!(records.iter().all(|record| record.input.season.is_none()));
    drop(connection);

    let summary = auto_import::auto_import_pending(&pool).await?;
    assert_eq!(summary.imported, 0);
    assert_eq!(summary.reviews.len(), 2);
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM payments")
            .fetch_one(&pool)
            .await?,
        0
    );
    Ok(())
}

async fn staff(pool: &PgPool) -> Result<Staff> {
    Ok(sqlx::query_as("INSERT INTO staff (first_name, last_name, email, comment) VALUES ('Test', 'Member', 'old@example.org', '') RETURNING *")
        .fetch_one(pool).await?)
}

async fn need(pool: &PgPool, name: &str) -> Result<Need> {
    let pole: uuid::Uuid = sqlx::query_scalar(
        "INSERT INTO poles (name, slug, needs_validation) VALUES ($1, $1, true) RETURNING id",
    )
    .bind(name)
    .fetch_one(pool)
    .await?;
    Ok(sqlx::query_as("INSERT INTO needs (day, pole, quantity, nightly) VALUES (current_date + 7, $1, 2, false) RETURNING *")
        .bind(pole).fetch_one(pool).await?)
}

#[sqlx::test]
#[ignore = "requires DATABASE_URL pointing to PostgreSQL"]
async fn planning_requires_validated_enrollment(pool: PgPool) -> Result<()> {
    let person = staff(&pool).await?;
    let need = need(&pool, "Validation").await?;
    assert!(!can_register_for_need(&pool, person.id, need.id).await?);
    add_role(&pool, person.id, need.pole, false).await?;
    assert!(!can_register_for_need(&pool, person.id, need.id).await?);
    update_role(&pool, person.id, need.pole, Some(true), None).await?;
    assert!(can_register_for_need(&pool, person.id, need.id).await?);
    Ok(())
}

#[sqlx::test]
#[ignore = "requires DATABASE_URL pointing to PostgreSQL"]
async fn concurrent_planning_checks_are_atomic(pool: PgPool) -> Result<()> {
    let person = staff(&pool).await?;
    let first = need(&pool, "First").await?;
    let second = need(&pool, "Second").await?;
    for need in [&first, &second] {
        add_role(&pool, person.id, need.pole, true).await?;
    }
    let (a, b) = tokio::join!(
        planning::toggle(&pool, person.id, first.id, "first", true),
        planning::toggle(&pool, person.id, second.id, "first", true)
    );
    assert_ne!(a.is_ok(), b.is_ok());
    assert!(
        matches!(a, Err(planning::Error::Conflict(_)))
            || matches!(b, Err(planning::Error::Conflict(_)))
    );
    let winner = if a.is_ok() { first.id } else { second.id };
    let (a, b) = tokio::join!(
        planning::toggle(&pool, person.id, winner, "first", true),
        planning::toggle(&pool, person.id, winner, "second", true)
    );
    a?;
    b?;
    assert_eq!(
        get_presence(&pool, winner, person.id).await?,
        Some((true, true))
    );
    Ok(())
}

#[sqlx::test]
#[ignore = "requires DATABASE_URL pointing to PostgreSQL"]
async fn leaving_or_revoking_a_pole_clears_future_presence(pool: PgPool) -> Result<()> {
    let person = staff(&pool).await?;
    let future = need(&pool, "Leaving").await?;
    add_role(&pool, person.id, future.pole, true).await?;
    planning::toggle(&pool, person.id, future.id, "first", true).await?;
    let past: uuid::Uuid = sqlx::query_scalar("INSERT INTO needs (day, pole, quantity, nightly) VALUES (current_date - 7, $1, 2, false) RETURNING id")
        .bind(future.pole).fetch_one(&pool).await?;
    upsert_presence(&pool, past, person.id, true, false).await?;
    remove_role(&pool, person.id, future.pole).await?;
    assert!(get_presence(&pool, future.id, person.id).await?.is_none());
    assert!(get_presence(&pool, past, person.id).await?.is_some());
    add_role(&pool, person.id, future.pole, true).await?;
    planning::toggle(&pool, person.id, future.id, "first", true).await?;
    update_role(&pool, person.id, future.pole, Some(false), None).await?;
    assert!(get_presence(&pool, future.id, person.id).await?.is_none());
    Ok(())
}

#[sqlx::test]
#[ignore = "requires DATABASE_URL pointing to PostgreSQL"]
async fn shortage_counts_the_least_filled_half(pool: PgPool) -> Result<()> {
    let need = need(&pool, "Coverage").await?;
    for _ in 0..2 {
        let person = staff(&pool).await?;
        upsert_presence(&pool, need.id, person.id, true, false).await?;
    }
    let coverage = get_upcoming_needs_deficit(&pool, need.day, need.day).await?;
    assert_eq!(coverage[0].3, 0);
    sqlx::query("UPDATE presence SET second_half = true")
        .execute(&pool)
        .await?;
    let coverage = get_upcoming_needs_deficit(&pool, need.day, need.day).await?;
    assert_eq!(coverage[0].3, 2);
    Ok(())
}

#[sqlx::test]
#[ignore = "requires DATABASE_URL pointing to PostgreSQL"]
async fn unimport_uses_june_to_may_seasons(pool: PgPool) -> Result<()> {
    let person = staff(&pool).await?;
    let need = need(&pool, "Season").await?;
    for date in ["2025-05-31", "2025-06-01", "2026-05-31", "2026-06-01"] {
        let id: uuid::Uuid = sqlx::query_scalar("INSERT INTO needs (day, pole, quantity, nightly) VALUES ($1::text::date, $2, 1, false) RETURNING id")
            .bind(date).bind(need.pole).fetch_one(&pool).await?;
        upsert_presence(&pool, id, person.id, true, false).await?;
    }
    assert_eq!(
        get_unimport_consequences(&pool, person.id, uuid::Uuid::new_v4(), 2026)
            .await?
            .presences,
        2
    );
    Ok(())
}

#[sqlx::test]
#[ignore = "requires DATABASE_URL pointing to PostgreSQL"]
async fn retired_addresses_preserve_household_delivery(pool: PgPool) -> Result<()> {
    let first = staff(&pool).await?;
    let second = staff(&pool).await?;
    update_staff_contact(&pool, first.id, "new@example.org", None).await?;
    let count = "SELECT count(*) FROM mailchimp_retired_emails r WHERE NOT EXISTS (SELECT 1 FROM staff s WHERE lower(trim(s.email)) = r.email)";
    assert_eq!(
        sqlx::query_scalar::<_, i64>(count).fetch_one(&pool).await?,
        0
    );
    update_staff_contact(&pool, second.id, "other@example.org", None).await?;
    assert_eq!(
        sqlx::query_scalar::<_, i64>(count).fetch_one(&pool).await?,
        1
    );
    Ok(())
}

#[sqlx::test]
#[ignore = "requires DATABASE_URL pointing to PostgreSQL"]
async fn email_updates_revoke_old_links(pool: PgPool) -> Result<()> {
    let person = staff(&pool).await?;
    let token = create_login_token(&pool, person.id, &person.email).await?;
    update_staff_contact(&pool, person.id, "new@example.org", None).await?;
    assert!(
        consume_login_token(&pool, person.id, token)
            .await?
            .is_none()
    );
    assert!(
        create_login_token(&pool, person.id, &person.email)
            .await
            .is_err()
    );
    update_staff_contact(&pool, person.id, &person.email, None).await?;
    assert!(
        consume_login_token(&pool, person.id, token)
            .await?
            .is_none()
    );
    let token = create_login_token(&pool, person.id, &person.email).await?;
    assert!(
        consume_login_token(&pool, person.id, token)
            .await?
            .is_some()
    );
    Ok(())
}

#[sqlx::test]
#[ignore = "requires DATABASE_URL pointing to PostgreSQL"]
async fn session_cap_keeps_recent_sessions(pool: PgPool) -> Result<()> {
    let person = staff(&pool).await?;
    let oldest = create_session(&pool, person.id, None, None).await?;
    sqlx::query("UPDATE sessions SET last_seen = now() - interval '1 day' WHERE id = $1")
        .bind(oldest)
        .execute(&pool)
        .await?;
    let mut recent = vec![];
    for _ in 0..MAX_SESSIONS_PER_STAFF {
        recent.push(create_session(&pool, person.id, None, None).await?);
    }
    assert!(get_session_staff(&pool, oldest).await?.is_none());
    for id in recent {
        assert!(get_session_staff(&pool, id).await?.is_some());
    }
    Ok(())
}

#[sqlx::test]
#[ignore = "requires DATABASE_URL pointing to PostgreSQL"]
async fn backup_roundtrip_preserves_reviews_news_and_sequences(pool: PgPool) -> Result<()> {
    sqlx::raw_sql("INSERT INTO memberships (helloasso_order_id, helloasso_item_id) VALUES (1,1);
        INSERT INTO auto_import_reviews (helloasso_item_id, reason) VALUES (1, 'deliberately unimported');
        INSERT INTO news (guid, text, link) VALUES ('test', 'News', 'https://example.org');
        INSERT INTO qualifications (name) VALUES ('First');
        SELECT setval('qualifications_id_seq', 100);").execute(&pool).await?;
    let backup = backup_all_tables(&pool).await?;
    sqlx::raw_sql("TRUNCATE qualifications RESTART IDENTITY CASCADE; DELETE FROM news; DELETE FROM auto_import_reviews;").execute(&pool).await?;
    restore_from_sql(&pool, &backup).await?;
    let reason: String =
        sqlx::query_scalar("SELECT reason FROM auto_import_reviews WHERE helloasso_item_id = 1")
            .fetch_one(&pool)
            .await?;
    assert_eq!(reason, "deliberately unimported");
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM news")
            .fetch_one(&pool)
            .await?,
        1
    );
    assert_eq!(
        sqlx::query_scalar::<_, i32>(
            "INSERT INTO qualifications (name) VALUES ('Next') RETURNING id"
        )
        .fetch_one(&pool)
        .await?,
        101
    );
    assert!(
        restore_from_sql(&pool, "TRUNCATE news;\nINVALID SQL;")
            .await
            .is_err()
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM news")
            .fetch_one(&pool)
            .await?,
        1
    );
    Ok(())
}
