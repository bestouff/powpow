use super::*;
use models::CashPaymentType;
use serde_json::Value;

async fn submit(app: &Router, cookie: &str, category: &str) -> Response {
    app.clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/cash")
                .header("cookie", cookie)
                .header("content-type", "application/x-www-form-urlencoded")
                .body(Body::from(format!(
                    "first_name=Cash&last_name={category}&email={category}%40example.org&date={}&amount=20&payment_method=check&payment_type={category}",
                    chrono::Local::now().date_naive()
                )))
                .unwrap(),
        )
        .await
        .unwrap()
}

#[sqlx::test]
#[ignore = "requires DATABASE_URL pointing to PostgreSQL"]
async fn cash_categories_are_saved_and_only_memberships_are_imported(
    pool: PgPool,
) -> anyhow::Result<()> {
    let state = state(pool);
    let (admin, cookie) = member(&state, "admin@example.org").await?;
    sqlx::query("UPDATE staff SET is_admin = true WHERE id = $1")
        .bind(admin.id)
        .execute(&state.db)
        .await?;
    let app = build_router(state.clone());
    let form =
        response_text(request(&app, "GET", "/cash?form=1", Some(&cookie), Value::Null).await)
            .await?;
    assert!(form.contains("<select id=\"payment-type\" name=\"payment_type\" required>"));
    assert!(!form.contains("name=\"is_membership\""));
    assert!(!form.contains("value=\"other\""));

    let mut membership_id = None;
    for (category, expected, label) in [
        ("membership", CashPaymentType::Membership, "Adhésion"),
        ("gift", CashPaymentType::Gift, "Don"),
        ("season_pass", CashPaymentType::SeasonPass, "Forfait saison"),
    ] {
        assert!(form.contains(&format!("value=\"{category}\"")));
        let response = submit(&app, &cookie, category).await;
        assert_eq!(
            response.status(),
            StatusCode::SEE_OTHER,
            "{}",
            response_text(response).await?
        );
        let cash: models::Cash = sqlx::query_as("SELECT * FROM cash WHERE email = $1")
            .bind(format!("{category}@example.org"))
            .fetch_one(&state.db)
            .await?;
        assert_eq!(cash.payment_type, expected);
        assert_eq!(cash.payment_method, "check");
        assert_eq!(cash.amount, 20);
        let staff = database::get_staff_for_cash(&state.db, cash.id).await?;
        assert_eq!(staff.is_some(), expected == CashPaymentType::Membership);
        if let Some(staff) = staff {
            membership_id = Some(cash.id);
            assert_eq!(
                database::get_staff_payment_history(&state.db, staff).await?[0].item_type,
                label
            );
        } else {
            assert!(matches!(
                database::manual_import::context(
                    &mut *state.db.acquire().await?,
                    crate::auto_import::Source::Cash(cash.id)
                )
                .await,
                Err(database::manual_import::Error::NotMembership)
            ));
        }
        let page =
            response_text(request(&app, "GET", "/cash", Some(&cookie), Value::Null).await).await?;
        assert!(page.contains(&format!(">{label}</span>")));
        assert!(!page.contains(&format!("/cash-import/{}", cash.id)));
    }
    assert_eq!(database::count_unimported_cash(&state.db).await?, 0);
    for category in ["", "other", "invalid", "Membership"] {
        assert_eq!(
            submit(&app, &cookie, category).await.status(),
            StatusCode::UNPROCESSABLE_ENTITY
        );
    }
    assert_eq!(database::get_all_cash_payments(&state.db).await?.len(), 4);

    // Only the unlinked membership belongs in the import queue and daily digest.
    let id = membership_id.unwrap();
    sqlx::query("DELETE FROM payments WHERE cash_id = $1")
        .bind(id)
        .execute(&state.db)
        .await?;
    assert_eq!(database::count_unimported_cash(&state.db).await?, 1);
    assert_eq!(
        database::list_unimported_names(&state.db, get_current_season())
            .await?
            .len(),
        1
    );
    let page =
        response_text(request(&app, "GET", "/cash", Some(&cookie), Value::Null).await).await?;
    assert!(page.contains(&format!("/cash-import/{id}")));
    assert!(page.contains("À importer: 1</span>"));
    Ok(())
}
