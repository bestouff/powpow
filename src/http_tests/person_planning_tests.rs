use super::*;

#[sqlx::test]
#[ignore = "requires DATABASE_URL pointing to PostgreSQL"]
async fn personal_planning_shows_half_day_coverage_and_refreshes_after_toggles(
    pool: PgPool,
) -> anyhow::Result<()> {
    let state = state(pool);
    let (person, cookie) = member(&state, "personal-planning@example.org").await?;
    let pole: uuid::Uuid = sqlx::query_scalar(
        "INSERT INTO poles (name, slug, needs_validation) VALUES ('Renfort', 'personal-renfort', false) RETURNING id",
    ).fetch_one(&state.db).await?;
    database::add_role(&state.db, person.id, pole, true).await?;
    let day = chrono::Utc::now().date_naive() + chrono::Duration::days(7);
    let need = database::upsert_need(&state.db, pole, day, 3, 2, false).await?;
    let night = database::upsert_need(&state.db, pole, day.succ_opt().unwrap(), 4, 2, true).await?;
    let empty = database::upsert_need(
        &state.db,
        pole,
        day + chrono::Duration::days(2),
        2,
        1,
        false,
    )
    .await?;
    let optional = database::upsert_need(
        &state.db,
        pole,
        day + chrono::Duration::days(3),
        1,
        0,
        false,
    )
    .await?;
    for (opening_day, status) in [
        (need.day, models::OpeningDayStatus::Reserved),
        (night.day, models::OpeningDayStatus::Validated),
        (empty.day, models::OpeningDayStatus::Canceled),
    ] {
        sqlx::query("INSERT INTO opening_days (day, status) VALUES ($1, $2)")
            .bind(opening_day)
            .bind(status)
            .execute(&state.db)
            .await?;
    }
    database::upsert_need(
        &state.db,
        pole,
        day - chrono::Duration::days(14),
        99,
        99,
        false,
    )
    .await?;
    for (index, first, second) in [
        (0, true, true),
        (1, true, true),
        (2, false, true),
        (3, false, false),
    ] {
        let (volunteer, _) = member(&state, &format!("personal-peer-{index}@example.org")).await?;
        sqlx::query("UPDATE staff SET first_name = $1 WHERE id = $2")
            .bind(["Alice", "Basile", "Chloé", "Absent"][index])
            .bind(volunteer.id)
            .execute(&state.db)
            .await?;
        database::add_role(&state.db, volunteer.id, pole, true).await?;
        database::upsert_presence(&state.db, need.id, volunteer.id, first, second).await?;
        database::upsert_presence(&state.db, night.id, volunteer.id, index < 3, index == 0).await?;
    }
    let entries = database::get_person_calendar(&state.db, person.id).await?;
    assert_eq!(entries.len(), 4);
    for (id, first, second, opening_status) in [
        (need.id, 2, 3, Some(models::OpeningDayStatus::Reserved)),
        (night.id, 3, 1, Some(models::OpeningDayStatus::Validated)),
        (empty.id, 0, 0, Some(models::OpeningDayStatus::Canceled)),
        (optional.id, 0, 0, None),
    ] {
        let entry = entries.iter().find(|entry| entry.need.id == id).unwrap();
        assert_eq!((entry.filled_first, entry.filled_second), (first, second));
        assert_eq!(entry.opening_status, opening_status);
        assert!(!entry.first_half && !entry.second_half);
    }
    let app = build_router(state.clone());
    let path = format!("/person/{}", person.id);
    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(&path)
                .header("cookie", &cookie)
                .header("x-forwarded-prefix", "/powpow")
                .body(Body::empty())?,
        )
        .await?;
    assert_eq!(response.status(), StatusCode::OK);
    let body = response_text(response).await?;
    assert!(body.contains("bénévoles inscrits / le besoin confortable"));
    assert!(body.contains("Rouge : minimum non atteint"));
    assert!(body.contains("Orange : minimum atteint, renfort souhaité"));
    assert!(body.contains("Vert : besoin confortable atteint"));
    assert!(body.contains("votre présence, incluse dans les compteurs"));
    assert!(body.contains("Minimum : 2 / créneau"));
    assert!(body.contains("href=\"/powpow/calendar/personal-renfort\""));
    assert!(body.contains("<span>soir</span>"));
    assert!(body.contains("<span>nuit</span>"));
    for (half, title) in [
        (
            "first",
            "Besoin minimal : 2 ; confortable : 3\n\nInscrits :\nAlice Member\nBasile Member",
        ),
        (
            "second",
            "Besoin minimal : 2 ; confortable : 3\n\nInscrits :\nAlice Member\nBasile Member\nChloé Member",
        ),
        (
            "first",
            "Besoin minimal : 2 ; confortable : 4\n\nInscrits :\nAlice Member\nBasile Member\nChloé Member",
        ),
        (
            "second",
            "Besoin minimal : 2 ; confortable : 4\n\nInscrits :\nAlice Member",
        ),
        (
            "first",
            "Besoin minimal : 1 ; confortable : 2\n\nAucun inscrit",
        ),
    ] {
        assert!(body.contains(&format!("data-half=\"{half}\" title=\"{title}\"")));
    }
    assert!(!body.contains("Absent Member"));
    let opening_row = body
        .split("class=\"cal-opening-row\"")
        .nth(1)
        .unwrap()
        .split("</tr>")
        .next()
        .unwrap();
    for label in [
        "Ouverture",
        "Prévu",
        "Confirmé (Go)",
        "Annulé (No-Go)",
        "Aucune ouverture prévue",
    ] {
        assert!(opening_row.contains(label));
    }
    for (filled, target, class) in [
        (2, 3, "warning-dark"),
        (3, 3, "success"),
        (3, 4, "warning-dark"),
        (1, 4, "danger"),
        (0, 2, "danger"),
        (0, 1, "warning-dark"),
    ] {
        assert!(body.contains(&format!("class=\"pcal-count has-text-{class}\" aria-live=\"polite\"><span class=\"cal-count-filled\">{filled}</span><span class=\"cal-count-target\">/{target}</span>")));
    }
    // The returned totals include other volunteers and idempotent retries.
    for (half, value, first, second, filled_first, filled_second) in [
        ("first", true, true, false, 3, 3),
        ("first", true, true, false, 3, 3),
        ("second", true, true, true, 3, 4),
        ("first", false, false, true, 2, 4),
        ("second", false, false, false, 2, 3),
    ] {
        let response = request(&app, "POST", "/api/calendar/toggle", Some(&cookie),
            serde_json::json!({"needs_id": need.id, "staff_id": person.id, "half": half, "value": value})).await;
        assert_eq!(response.status(), StatusCode::OK);
        let data: serde_json::Value = serde_json::from_str(&response_text(response).await?)?;
        let mut first_title =
            "Besoin minimal : 2 ; confortable : 3\n\nInscrits :\nAlice Member\nBasile Member"
                .to_string();
        let mut second_title = "Besoin minimal : 2 ; confortable : 3\n\nInscrits :\nAlice Member\nBasile Member\nChloé Member".to_string();
        if first {
            first_title.push_str("\nTest Member");
        }
        if second {
            second_title.push_str("\nTest Member");
        }
        assert_eq!(
            data,
            serde_json::json!({"success": true, "first_half": first, "second_half": second, "filled_first": filled_first, "filled_second": filled_second, "first_title": first_title, "second_title": second_title})
        );
        let entries = database::get_person_calendar(&state.db, person.id).await?;
        let entry = entries
            .iter()
            .find(|entry| entry.need.id == need.id)
            .unwrap();
        assert_eq!(
            (
                entry.first_half,
                entry.second_half,
                entry.filled_first,
                entry.filled_second
            ),
            (first, second, filled_first, filled_second)
        );
    }
    // Removing the last volunteer restores the empty-slot tooltip.
    for (value, names) in [(true, "Inscrits :\nTest Member"), (false, "Aucun inscrit")] {
        let response = request(&app, "POST", "/api/calendar/toggle", Some(&cookie),
            serde_json::json!({"needs_id": empty.id, "staff_id": person.id, "half": "first", "value": value})).await;
        assert_eq!(response.status(), StatusCode::OK);
        let data: serde_json::Value = serde_json::from_str(&response_text(response).await?)?;
        assert_eq!(
            data["first_title"],
            format!("Besoin minimal : 1 ; confortable : 2\n\n{names}")
        );
        assert_eq!(
            data["second_title"],
            "Besoin minimal : 1 ; confortable : 2\n\nAucun inscrit"
        );
    }
    // A chief from another pôle can inspect this planning, but cannot edit it.
    let (chief, chief_cookie) = member(&state, "personal-other-chief@example.org").await?;
    let other_pole: uuid::Uuid = sqlx::query_scalar(
        "INSERT INTO poles (name, slug, needs_validation) VALUES ('Autre', 'personal-other', false) RETURNING id",
    ).fetch_one(&state.db).await?;
    database::add_role(&state.db, chief.id, other_pole, true).await?;
    database::update_role(&state.db, chief.id, other_pole, None, Some(true)).await?;
    let body = response_text(
        request(
            &app,
            "GET",
            &path,
            Some(&chief_cookie),
            serde_json::Value::Null,
        )
        .await,
    )
    .await?;
    assert!(body.contains("pcal-count has-text-warning-dark"));
    assert!(body.contains("présence de ce bénévole, incluse dans les compteurs"));
    assert!(body.contains("Inscrits :\nAlice Member\nBasile Member"));
    assert!(!body.contains("class=\"pcal-presence-cb\""));
    let response = request(&app, "POST", "/api/calendar/toggle", Some(&chief_cookie),
        serde_json::json!({"needs_id": need.id, "staff_id": person.id, "half": "first", "value": true})).await;
    assert_eq!(response.status(), StatusCode::FORBIDDEN);
    Ok(())
}
