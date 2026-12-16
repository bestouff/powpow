use super::*;

#[sqlx::test]
#[ignore = "requires DATABASE_URL pointing to PostgreSQL"]
async fn game_favicon_follows_the_homepage_with_proxy_prefixes(pool: PgPool) -> anyhow::Result<()> {
    let mut state = state(pool);
    state.config.plan_directory =
        Some(std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("plan"));
    let (person, cookie) = member(&state, "unpaid-favicon@example.org").await?;
    sqlx::query("DELETE FROM payments WHERE staff = $1")
        .bind(person.id)
        .execute(&state.db)
        .await?;
    let app = build_router(state.clone());

    for path in ["/plan/", "/plan/credits.html"] {
        let body =
            response_text(request(&app, "GET", path, None, serde_json::Value::Null).await).await?;
        assert!(body.contains(r#"rel="icon" href="../favicon.ico""#));
    }
    // Replacing and removing the CMS image must not leave the old icon cached.
    for image in [Some(b"first".to_vec()), Some(b"second".to_vec()), None] {
        let id = if let Some(data) = image.as_ref() {
            Some(
                database::create_content_image(&state.db, data.clone(), "image/png", "icon.png")
                    .await?,
            )
        } else {
            None
        };
        database::update_content(&state.db, "favicon", "Station", "", id, None, None).await?;
        for prefix in ["", "/powpow"] {
            for session in ["", cookie.as_str()] {
                for method in ["GET", "HEAD"] {
                    let response = app
                        .clone()
                        .oneshot(
                            Request::builder()
                                .method(method)
                                .uri("/favicon.ico")
                                .header("x-forwarded-prefix", prefix)
                                .header("cookie", session)
                                .body(Body::empty())?,
                        )
                        .await?;
                    assert_eq!(response.headers()["cache-control"], "no-cache");
                    if let Some(id) = id {
                        assert_eq!(response.status(), StatusCode::TEMPORARY_REDIRECT);
                        let location = format!("{prefix}/content-images/{id}");
                        assert_eq!(response.headers()["location"], location);
                        let home = app
                            .clone()
                            .oneshot(
                                Request::builder()
                                    .uri("/")
                                    .header("x-forwarded-prefix", prefix)
                                    .body(Body::empty())?,
                            )
                            .await?;
                        assert!(
                            response_text(home)
                                .await?
                                .contains(&format!(r#"rel="icon" href="{location}""#))
                        );
                    } else {
                        assert_eq!(response.status(), StatusCode::NOT_FOUND);
                    }
                    if method == "HEAD" {
                        assert_eq!(response_text(response).await?, "");
                    }
                }
            }
        }
        if let Some(id) = id {
            let response = request(
                &app,
                "GET",
                &format!("/content-images/{id}"),
                Some(&cookie),
                serde_json::Value::Null,
            )
            .await;
            assert_eq!(response.status(), StatusCode::OK);
            assert_eq!(
                to_bytes(response.into_body(), 100).await?.as_ref(),
                image.unwrap()
            );
        }
    }
    Ok(())
}

#[sqlx::test]
#[ignore = "requires DATABASE_URL pointing to PostgreSQL"]
async fn equipments_api_is_public_and_lists_statuses(pool: PgPool) -> anyhow::Result<()> {
    let state = state(pool);
    sqlx::query("UPDATE equipments SET status = 'open' WHERE name = 'Ecole' AND equipment_type = 'ski-slope'")
        .execute(&state.db)
        .await?;
    sqlx::query("UPDATE equipments SET status = 'partial' WHERE name = 'Sauzet' AND equipment_type = 'ski-tow'")
        .execute(&state.db)
        .await?;
    sqlx::query("UPDATE equipments SET difficulty = 'noire' WHERE name = 'Bois Bossu' AND equipment_type = 'ski-slope'")
        .execute(&state.db)
        .await?;
    let (person, cookie) = member(&state, "unpaid-plan@example.org").await?;
    sqlx::query("DELETE FROM payments WHERE staff = $1")
        .bind(person.id)
        .execute(&state.db)
        .await?;
    let app = build_router(state.clone());
    for session in [None, Some(cookie.as_str())] {
        let response = request(
            &app,
            "GET",
            "/api/equipments",
            session,
            serde_json::Value::Null,
        )
        .await;
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(response.headers()["cache-control"], "public, max-age=60");
        let list: Vec<serde_json::Value> = serde_json::from_str(&response_text(response).await?)?;
        assert_eq!(list.len(), 14);
        assert!(list.contains(
            &serde_json::json!({"name": "Ecole", "type": "ski-slope", "status": "open", "difficulty": "green"})
        ));
        assert!(list.contains(
            &serde_json::json!({"name": "Sauzet", "type": "ski-tow", "status": "partial", "difficulty": null})
        ));
        assert!(list.contains(
            &serde_json::json!({"name": "La Combe", "type": "ski-slope", "status": "closed", "difficulty": "red"})
        ));
        assert!(list.contains(
            &serde_json::json!({"name": "Le S", "type": "ski-slope", "status": "closed", "difficulty": "blue"})
        ));
        assert!(list.contains(
            &serde_json::json!({"name": "Bois Bossu", "type": "ski-slope", "status": "closed", "difficulty": "black"})
        ));
        // Pas d'identifiant interne ni d'autre champ.
        assert!(list.iter().all(|e| e.as_object().unwrap().len() == 4));
    }
    sqlx::query("UPDATE equipments SET difficulty = 'rouge' WHERE name = 'Le S' AND equipment_type = 'ski-slope'")
        .execute(&state.db).await?;
    let response = request(
        &app,
        "GET",
        "/api/equipments",
        None,
        serde_json::Value::Null,
    )
    .await;
    let list: Vec<serde_json::Value> = serde_json::from_str(&response_text(response).await?)?;
    assert!(list.contains(&serde_json::json!({"name": "Le S", "type": "ski-slope", "status": "closed", "difficulty": "red"})));
    Ok(())
}

#[sqlx::test]
#[ignore = "requires DATABASE_URL pointing to PostgreSQL"]
async fn plan_serves_game_files_publicly_and_stays_in_its_directory(
    pool: PgPool,
) -> anyhow::Result<()> {
    let directory = tempfile::tempdir()?;
    let root = directory.path().join("plan");
    std::fs::create_dir_all(root.join("js"))?;
    std::fs::create_dir_all(root.join("assets"))?;
    std::fs::write(
        root.join("index.html"),
        "<!doctype html><title>Plan</title>",
    )?;
    std::fs::write(root.join("js/ride.js"), "console.log('ride')")?;
    std::fs::write(root.join("assets/hilaire.gz"), [0x1f, 0x8b, 8, 0])?;
    std::fs::write(root.join(".env"), "SECRET=1")?;
    std::fs::write(directory.path().join("outside.txt"), "secret")?;
    std::os::unix::fs::symlink(directory.path().join("outside.txt"), root.join("leak.txt"))?;
    std::os::unix::fs::symlink(directory.path(), root.join("escape"))?;
    std::os::unix::fs::symlink(root.join(".env"), root.join("hidden.txt"))?;
    std::os::unix::fs::symlink(root.join("js"), root.join("linked-js"))?;
    rustix::fs::mkfifoat(
        rustix::fs::CWD,
        root.join("pipe"),
        rustix::fs::Mode::RUSR | rustix::fs::Mode::WUSR,
    )?;

    // Sans PLAN_DIRECTORY, le plan n'existe pas.
    let app = build_router(state(pool.clone()));
    let response = request(&app, "GET", "/plan/", None, serde_json::Value::Null).await;
    assert_eq!(response.status(), StatusCode::NOT_FOUND);

    let mut state = state(pool);
    state.config.plan_directory = Some(root.clone());
    let (person, cookie) = member(&state, "unpaid-plan-files@example.org").await?;
    sqlx::query("DELETE FROM payments WHERE staff = $1")
        .bind(person.id)
        .execute(&state.db)
        .await?;
    let app = build_router(state);

    for session in [None, Some(cookie.as_str())] {
        let response = request(&app, "GET", "/plan/", session, serde_json::Value::Null).await;
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response.headers()["content-type"],
            "text/html; charset=utf-8"
        );
        assert_eq!(response.headers()["cache-control"], "no-cache");
        assert!(response.headers().contains_key("content-security-policy"));
        assert!(
            response_text(response)
                .await?
                .contains("<title>Plan</title>")
        );

        let response = request(
            &app,
            "GET",
            "/plan/js/ride.js",
            session,
            serde_json::Value::Null,
        )
        .await;
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response.headers()["content-type"],
            "application/javascript; charset=utf-8"
        );
        assert_eq!(response_text(response).await?, "console.log('ride')");

        let response = request(
            &app,
            "GET",
            "/plan/assets/hilaire.gz",
            session,
            serde_json::Value::Null,
        )
        .await;
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(response.headers()["content-type"], "application/gzip");
        assert_eq!(response.headers()["content-length"], "4");
        assert_eq!(response.headers()["cache-control"], "public, max-age=86400");
    }

    for path in [
        "/plan/../outside.txt",
        "/plan/%2e%2e/outside.txt",
        "/plan/js/%2e%2e/%2e%2e/outside.txt",
        "/plan/.env",
        "/plan/missing.js",
        "/plan/js",
        "/plan/leak.txt",
        "/plan/escape/outside.txt",
        "/plan/hidden.txt",
        "/plan/linked-js/ride.js",
        "/plan/pipe",
    ] {
        let response = tokio::time::timeout(
            std::time::Duration::from_secs(2),
            request(&app, "GET", path, None, serde_json::Value::Null),
        )
        .await?;
        assert_eq!(response.status(), StatusCode::NOT_FOUND, "{path}");
    }

    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/plan")
                .header("x-forwarded-prefix", "/powpow")
                .body(Body::empty())?,
        )
        .await?;
    assert_eq!(response.status(), StatusCode::PERMANENT_REDIRECT);
    assert_eq!(response.headers()["location"], "/powpow/plan/");
    Ok(())
}

#[sqlx::test]
#[ignore = "requires DATABASE_URL pointing to PostgreSQL"]
async fn home_shows_colored_mini_map_and_plan_button_only_when_configured(
    pool: PgPool,
) -> anyhow::Result<()> {
    sqlx::query("UPDATE equipments SET status = 'open' WHERE name = 'Le S' AND equipment_type = 'ski-slope'")
        .execute(&pool)
        .await?;
    let app = build_router(state(pool.clone()));
    let body =
        response_text(request(&app, "GET", "/", None, serde_json::Value::Null).await).await?;
    assert!(body.contains("class=\"trail-map-svg\""));
    assert!(body.contains("Le S · Ouverte"));
    assert!(body.contains(r##"stroke="#2196f3" data-i="4""##));
    assert!(!body.contains("Tester les pistes en 3D"));
    assert!(!body.contains("href=\"/plan/\""));

    let mut state = state(pool);
    state.config.plan_directory = Some(std::env::temp_dir());
    let app = build_router(state);
    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/")
                .header("x-forwarded-prefix", "/powpow")
                .body(Body::empty())?,
        )
        .await?;
    let body = response_text(response).await?;
    assert!(body.contains("Tester les pistes en 3D"));
    assert!(body.contains("href=\"/powpow/plan/\""));
    Ok(())
}
