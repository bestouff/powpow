use super::*;

fn pole_payload(enabled: bool) -> serde_json::Value {
    serde_json::json!({
        "name": "Exploitation", "slug": "operations-test", "icon": "mountain-sun",
        "needs_validation": true, "default_nightly": false,
        "opening_day_typical_needed": 2, "opening_day_minimal_needed": 1,
        "can_manage_operations": enabled,
    })
}

async fn setup_operations(state: &AppState) -> anyhow::Result<models::Pole> {
    let pole = database::create_pole(
        &state.db,
        &database::PoleSettings {
            name: "Exploitation",
            slug: "operations-test",
            icon: "mountain-sun",
            needs_validation: true,
            default_nightly: false,
            permissions: models::PolePermissions {
                can_manage_operations: true,
                ..Default::default()
            },
            opening_day_typical_needed: 2,
            opening_day_minimal_needed: 1,
            whatsapp_group_url: None,
        },
    )
    .await?;
    let day = chrono::Local::now().date_naive();
    database::create_opening_days(&state.db, day, day, None).await?;
    Ok(pole)
}

async fn assert_status_access(
    state: &AppState,
    app: &Router,
    cookie: Option<&str>,
    expected: StatusCode,
) -> anyhow::Result<()> {
    let day = chrono::Local::now().date_naive();
    database::update_opening_day_status(&state.db, day, models::OpeningDayStatus::Reserved).await?;
    for (status, value) in [
        ("validated", models::OpeningDayStatus::Validated),
        ("canceled", models::OpeningDayStatus::Canceled),
        ("reserved", models::OpeningDayStatus::Reserved),
    ] {
        let response = request(
            app,
            "POST",
            "/api/calendar/opening-day/status",
            cookie,
            serde_json::json!({"day": day, "status": status}),
        )
        .await;
        assert_eq!(response.status(), expected, "opening day: {status}");
        let saved = database::get_opening_days_for_dates(&state.db, &[day]).await?;
        assert_eq!(
            saved[0].status,
            if expected == StatusCode::OK {
                value
            } else {
                models::OpeningDayStatus::Reserved
            }
        );
    }
    let equipments = database::get_all_equipments(&state.db).await?;
    for kind in [
        models::EquipmentType::SkiSlope,
        models::EquipmentType::SkiTow,
    ] {
        let equipment = equipments.iter().find(|e| e.kind == kind).unwrap();
        let response = request(
            app,
            "POST",
            &format!("/api/equipment/{}", equipment.id),
            cookie,
            serde_json::Value::Null,
        )
        .await;
        assert_eq!(response.status(), expected, "equipment: {}", equipment.name);
        let saved = database::get_all_equipments(&state.db).await?;
        let status = saved.iter().find(|e| e.id == equipment.id).unwrap().status;
        assert_eq!(
            status,
            if expected == StatusCode::OK {
                equipment.status.next()
            } else {
                equipment.status
            }
        );
    }
    Ok(())
}

async fn assert_controls(app: &Router, cookie: &str, allowed: bool) -> anyhow::Result<()> {
    for (path, marker) in [("/calendar", "opening-tag"), ("/today", "equip-cycle-btn")] {
        let response = request(app, "GET", path, Some(cookie), serde_json::Value::Null).await;
        assert_eq!(response.status(), StatusCode::OK);
        let body = response_text(response).await?;
        assert_eq!(body.contains(marker), allowed, "{path}: {marker}");
        if path == "/calendar" {
            assert_eq!(body.contains("id=\"gonogo-modal\""), allowed);
        }
    }
    Ok(())
}

#[sqlx::test]
#[ignore = "requires DATABASE_URL pointing to PostgreSQL"]
async fn operations_access_requires_a_validated_enabled_role_or_admin(
    pool: PgPool,
) -> anyhow::Result<()> {
    let state = state(pool);
    let pole = setup_operations(&state).await?;
    let disabled: uuid::Uuid = sqlx::query_scalar("INSERT INTO poles (name, slug, needs_validation) VALUES ('Other', 'other-operations', false) RETURNING id")
        .fetch_one(&state.db).await?;
    let app = build_router(state.clone());
    for (name, role, validated, chief, admin, god, allowed) in [
        ("outsider", None, false, false, false, false, false),
        ("pending", Some(pole.id), false, false, false, false, false),
        (
            "disabled-member",
            Some(disabled),
            true,
            false,
            false,
            false,
            false,
        ),
        (
            "disabled-chief",
            Some(disabled),
            true,
            true,
            false,
            false,
            false,
        ),
        ("operator", Some(pole.id), true, false, false, false, true),
        ("chief", Some(pole.id), true, true, false, false, true),
        ("admin", None, false, false, true, false, true),
        ("god", None, false, false, false, true, true),
    ] {
        let (person, cookie) = member(&state, &format!("{name}@example.org")).await?;
        sqlx::query("UPDATE staff SET is_admin = $2, is_god = $3 WHERE id = $1")
            .bind(person.id)
            .bind(admin || god)
            .bind(god)
            .execute(&state.db)
            .await?;
        if let Some(role) = role {
            database::add_role(&state.db, person.id, role, validated).await?;
            database::update_role(&state.db, person.id, role, None, Some(chief)).await?;
        }
        assert_status_access(
            &state,
            &app,
            Some(&cookie),
            if allowed {
                StatusCode::OK
            } else {
                StatusCode::FORBIDDEN
            },
        )
        .await?;
        assert_controls(&app, &cookie, allowed).await?;
        if !admin && !god {
            for path in [
                "/api/poles".to_string(),
                format!("/api/poles/{}", pole.id),
                "/api/calendar/opening-day".into(),
            ] {
                assert_eq!(
                    request(&app, "POST", &path, Some(&cookie), pole_payload(true))
                        .await
                        .status(),
                    StatusCode::FORBIDDEN
                );
            }
            assert_eq!(
                request(
                    &app,
                    "GET",
                    "/settings",
                    Some(&cookie),
                    serde_json::Value::Null
                )
                .await
                .status(),
                StatusCode::FORBIDDEN
            );
        }
        if name == "operator" {
            let calendar = response_text(
                request(
                    &app,
                    "GET",
                    "/calendar",
                    Some(&cookie),
                    serde_json::Value::Null,
                )
                .await,
            )
            .await?;
            assert!(!calendar.contains("id=\"open-add-modal\""));
            assert!(!calendar.contains("id=\"open-add-opening-day-modal\""));
            let (_, household_cookie) = member(&state, "operator@example.org").await?;
            assert_status_access(&state, &app, Some(&household_cookie), StatusCode::FORBIDDEN)
                .await?;
        }
    }
    assert_status_access(&state, &app, None, StatusCode::UNAUTHORIZED).await?;
    let calendar =
        response_text(request(&app, "GET", "/calendar", None, serde_json::Value::Null).await)
            .await?;
    assert!(!calendar.contains("opening-tag"));
    Ok(())
}

#[sqlx::test]
#[ignore = "requires DATABASE_URL pointing to PostgreSQL"]
async fn operations_setting_persists_and_revocations_apply_to_existing_sessions(
    pool: PgPool,
) -> anyhow::Result<()> {
    let state = state(pool);
    let (admin, admin_cookie) = member(&state, "admin@example.org").await?;
    sqlx::query("UPDATE staff SET is_admin = true WHERE id = $1")
        .bind(admin.id)
        .execute(&state.db)
        .await?;
    let app = build_router(state.clone());
    // Older clients omit the permission; new pôles remain disabled.
    let mut payload = pole_payload(false);
    payload
        .as_object_mut()
        .unwrap()
        .remove("can_manage_operations");
    assert_eq!(
        request(&app, "POST", "/api/poles", Some(&admin_cookie), payload)
            .await
            .status(),
        StatusCode::OK
    );
    let pole = database::get_pole_by_slug(&state.db, "operations-test")
        .await?
        .unwrap();
    assert!(!pole.permissions.can_manage_operations);
    let endpoint = format!("/api/poles/{}", pole.id);
    let (operator, cookie) = member(&state, "operator@example.org").await?;
    database::add_role(&state.db, operator.id, pole.id, true).await?;
    let day = chrono::Local::now().date_naive();
    database::create_opening_days(&state.db, day, day, None).await?;
    for enabled in [true, false, true] {
        assert_eq!(
            request(
                &app,
                "POST",
                &endpoint,
                Some(&admin_cookie),
                pole_payload(enabled)
            )
            .await
            .status(),
            StatusCode::OK
        );
        assert_eq!(
            database::get_pole_by_id(&state.db, pole.id)
                .await?
                .unwrap()
                .permissions
                .can_manage_operations,
            enabled
        );
        assert_status_access(
            &state,
            &app,
            Some(&cookie),
            if enabled {
                StatusCode::OK
            } else {
                StatusCode::FORBIDDEN
            },
        )
        .await?;
        assert_controls(&app, &cookie, enabled).await?;
        let settings = response_text(
            request(
                &app,
                "GET",
                "/settings",
                Some(&admin_cookie),
                serde_json::Value::Null,
            )
            .await,
        )
        .await?;
        let checkbox = settings
            .split("data-field=\"can_manage_operations\"")
            .nth(1)
            .unwrap()
            .split('>')
            .next()
            .unwrap();
        assert_eq!(checkbox.contains("checked"), enabled);
    }
    database::update_role(&state.db, operator.id, pole.id, Some(false), None).await?;
    assert_status_access(&state, &app, Some(&cookie), StatusCode::FORBIDDEN).await?;
    assert_controls(&app, &cookie, false).await?;
    for filter in [None, Some(vec![pole.id])] {
        let pending = database::get_pending_validations(&state.db, filter.as_deref()).await?;
        assert!(
            pending
                .iter()
                .any(|(s, p)| s.id == operator.id && p.permissions.can_manage_operations)
        );
    }
    database::update_role(&state.db, operator.id, pole.id, Some(true), None).await?;
    database::remove_role(&state.db, operator.id, pole.id).await?;
    assert_status_access(&state, &app, Some(&cookie), StatusCode::FORBIDDEN).await?;
    database::add_role(&state.db, operator.id, pole.id, true).await?;
    sqlx::query("DELETE FROM payments WHERE staff = $1")
        .bind(operator.id)
        .execute(&state.db)
        .await?;
    assert_status_access(&state, &app, Some(&cookie), StatusCode::FORBIDDEN).await?;
    for path in ["/calendar", "/today"] {
        assert_eq!(
            request(&app, "GET", path, Some(&cookie), serde_json::Value::Null)
                .await
                .status(),
            StatusCode::SEE_OTHER
        );
    }
    // Creation also persists an explicitly enabled permission.
    let mut payload = pole_payload(true);
    payload["slug"] = "enabled-creation".into();
    payload["name"] = "Enabled at creation".into();
    assert_eq!(
        request(&app, "POST", "/api/poles", Some(&admin_cookie), payload)
            .await
            .status(),
        StatusCode::OK
    );
    assert!(
        database::get_pole_by_slug(&state.db, "enabled-creation")
            .await?
            .unwrap()
            .permissions
            .can_manage_operations
    );
    Ok(())
}
