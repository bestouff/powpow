use super::*;

fn png() -> anyhow::Result<Vec<u8>> {
    let mut buffer = std::io::Cursor::new(Vec::new());
    image::DynamicImage::new_rgb8(2, 2).write_to(&mut buffer, image::ImageFormat::Png)?;
    Ok(buffer.into_inner())
}

async fn admin_cookie(state: &AppState) -> anyhow::Result<(models::Staff, String)> {
    let (person, cookie) = member(state, "markdown-admin@example.org").await?;
    sqlx::query("UPDATE staff SET is_admin = true WHERE id = $1")
        .bind(person.id)
        .execute(&state.db)
        .await?;
    Ok((person, cookie))
}

async fn multipart_request(
    app: &Router,
    path: &str,
    cookie: &str,
    fields: &[(&str, &[u8], Option<&str>)],
) -> anyhow::Result<Response> {
    let mut body = Vec::new();
    for (name, data, filename) in fields {
        body.extend_from_slice(
            format!("--editor-test\r\nContent-Disposition: form-data; name=\"{name}\"").as_bytes(),
        );
        if let Some(filename) = filename {
            // Deliberately wrong: the server must identify the bytes, not trust the MIME.
            body.extend_from_slice(
                format!("; filename=\"{filename}\"\r\nContent-Type: application/octet-stream")
                    .as_bytes(),
            );
        }
        body.extend_from_slice(b"\r\n\r\n");
        body.extend_from_slice(data);
        body.extend_from_slice(b"\r\n");
    }
    body.extend_from_slice(b"--editor-test--\r\n");
    Ok(app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(path)
                .header("cookie", cookie)
                .header("content-type", "multipart/form-data; boundary=editor-test")
                .header("x-forwarded-prefix", "/powpow")
                .body(Body::from(body))?,
        )
        .await?)
}

#[sqlx::test]
#[ignore = "requires DATABASE_URL pointing to PostgreSQL"]
async fn markdown_editor_requires_admin_and_previews_the_published_rendering(
    pool: PgPool,
) -> anyhow::Result<()> {
    let state = state(pool);
    let (_, cookie) = admin_cookie(&state).await?;
    let (_, member_cookie) = member(&state, "markdown-member@example.org").await?;
    let app = build_router(state.clone());
    for (session, expected) in [
        (None, StatusCode::UNAUTHORIZED),
        (Some(member_cookie.as_str()), StatusCode::FORBIDDEN),
    ] {
        for (method, path) in [
            ("POST", "/api/markdown/preview"),
            ("POST", "/api/markdown/images"),
            ("GET", "/api/markdown/gallery"),
            (
                "POST",
                "/api/markdown/gallery/00000000-0000-0000-0000-000000000001",
            ),
        ] {
            assert_eq!(
                request(
                    &app,
                    method,
                    path,
                    session,
                    serde_json::json!({"body": "test"})
                )
                .await
                .status(),
                expected
            );
        }
    }
    let editor = request(
        &app,
        "GET",
        "/admin/contents/privacy",
        Some(&cookie),
        serde_json::Value::Null,
    )
    .await;
    assert_eq!(editor.status(), StatusCode::OK);
    let editor = response_text(editor).await?;
    assert!(editor.contains("class=\"markdown-editor\""));
    assert!(editor.contains("data-md-mode=\"preview\""));
    assert!(editor.contains("data-md-gallery"));
    let body = "## Bonjour\n\n**Neige** et *soleil*\n\n| Jour | Ouverture |\n| --- | --- |\n| Samedi | Oui |\n\n![Piste](/content-images/00000000-0000-0000-0000-000000000001)\n\n[Station](https://example.org)\n\n<script>alert(1)</script><img src=x onerror=alert(1)>\n\n[Piège](javascript:alert(1))";
    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/markdown/preview")
                .header("cookie", &cookie)
                .header("x-forwarded-prefix", "/powpow")
                .header("content-type", "application/json")
                .body(Body::from(serde_json::to_vec(
                    &serde_json::json!({"body": body}),
                )?))?,
        )
        .await?;
    assert_eq!(response.status(), StatusCode::OK);
    let preview: serde_json::Value = serde_json::from_str(&response_text(response).await?)?;
    let html = preview["html"].as_str().unwrap();
    assert!(html.contains("<h2>Bonjour</h2>"));
    assert!(html.contains("<strong>Neige</strong>"));
    assert!(html.contains("<table>"));
    assert!(html.contains("src=\"/powpow/content-images/"));
    assert!(html.contains("noopener noreferrer"));
    for unsafe_html in ["<script", "onerror", "javascript:"] {
        assert!(!html.contains(unsafe_html));
    }
    let save = multipart_request(
        &app,
        "/admin/contents/privacy",
        &cookie,
        &[
            ("title", b"Newsletter", None),
            ("body", body.as_bytes(), None),
        ],
    )
    .await?;
    assert_eq!(save.status(), StatusCode::SEE_OTHER);
    assert_eq!(
        database::get_content(&state.db, "privacy")
            .await?
            .unwrap()
            .body,
        body
    );
    let published = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/privacy")
                .header("x-forwarded-prefix", "/powpow")
                .body(Body::empty())?,
        )
        .await?;
    assert!(response_text(published).await?.contains(html));
    // Saving a draft through a proxy does not bake that proxy into image paths.
    assert!(crate::markdown::render(body, "").contains("src=\"/content-images/"));
    Ok(())
}

#[sqlx::test]
#[ignore = "requires DATABASE_URL pointing to PostgreSQL"]
async fn markdown_images_are_validated_and_persisted_in_content_storage(
    pool: PgPool,
) -> anyhow::Result<()> {
    let state = state(pool);
    let (_, cookie) = admin_cookie(&state).await?;
    let app = build_router(state.clone());
    let image = png()?;
    let response = multipart_request(
        &app,
        "/api/markdown/images",
        &cookie,
        &[("image", &image, Some("neige.png"))],
    )
    .await?;
    assert_eq!(response.status(), StatusCode::CREATED);
    let uploaded: serde_json::Value = serde_json::from_str(&response_text(response).await?)?;
    let id = uuid::Uuid::parse_str(uploaded["id"].as_str().unwrap())?;
    let saved = database::get_content_image(&state.db, id).await?.unwrap();
    assert_eq!(saved.data, image);
    assert_eq!(saved.content_type, "image/png");
    assert_eq!(saved.filename, "neige.png");
    assert_eq!(uploaded["url"], format!("/content-images/{id}"));
    let served = request(
        &app,
        "GET",
        uploaded["url"].as_str().unwrap(),
        None,
        serde_json::Value::Null,
    )
    .await;
    assert_eq!(served.status(), StatusCode::OK);
    assert_eq!(served.headers()["content-type"], "image/png");
    assert_eq!(served.headers()["x-content-type-options"], "nosniff");
    assert_eq!(to_bytes(served.into_body(), 1000).await?.as_ref(), image);
    for data in [
        b"".as_slice(),
        b"<svg onload='alert(1)'></svg>",
        b"not an image",
    ] {
        assert_eq!(
            multipart_request(
                &app,
                "/api/markdown/images",
                &cookie,
                &[("image", data, Some("fake.png"))]
            )
            .await?
            .status(),
            StatusCode::BAD_REQUEST
        );
    }
    for size in [crate::markdown::MAX_IMAGE_BYTES, 2 * 1024 * 1024 + 1] {
        let mut oversized = image.clone();
        oversized.resize(size, 0);
        assert_eq!(
            multipart_request(
                &app,
                "/api/markdown/images",
                &cookie,
                &[("image", &oversized, Some("huge.png"))]
            )
            .await?
            .status(),
            StatusCode::PAYLOAD_TOO_LARGE
        );
    }
    assert_eq!(
        multipart_request(
            &app,
            "/api/markdown/images",
            &cookie,
            &[
                ("image", &image, Some("one.png")),
                ("image", &image, Some("two.png"))
            ]
        )
        .await?
        .status(),
        StatusCode::BAD_REQUEST
    );
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM content_images")
        .fetch_one(&state.db)
        .await?;
    assert_eq!(count, 1, "rejected uploads must not leave stored images");
    let mut below_limit = image;
    below_limit.resize(crate::markdown::MAX_IMAGE_BYTES - 1, 0);
    let response = multipart_request(
        &app,
        "/api/markdown/images",
        &cookie,
        &[("image", &below_limit, Some("just-small-enough.png"))],
    )
    .await?;
    assert_eq!(response.status(), StatusCode::CREATED);
    let uploaded: serde_json::Value = serde_json::from_str(&response_text(response).await?)?;
    let saved = database::get_content_image(
        &state.db,
        uuid::Uuid::parse_str(uploaded["id"].as_str().unwrap())?,
    )
    .await?
    .unwrap();
    assert_eq!(saved.data, below_limit);
    Ok(())
}

#[sqlx::test]
#[ignore = "requires DATABASE_URL pointing to PostgreSQL"]
async fn markdown_gallery_is_paginated_and_copies_survive_source_deletion(
    pool: PgPool,
) -> anyhow::Result<()> {
    let state = state(pool);
    let (person, cookie) = admin_cookie(&state).await?;
    let image = png()?;
    for _ in 0..25 {
        database::create_photo(&state.db, image.clone(), "image/png".into(), person.id).await?;
    }
    let app = build_router(state.clone());
    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/markdown/gallery")
                .header("cookie", &cookie)
                .header("x-forwarded-prefix", "/powpow")
                .body(Body::empty())?,
        )
        .await?;
    assert_eq!(response.status(), StatusCode::OK);
    let first: serde_json::Value = serde_json::from_str(&response_text(response).await?)?;
    assert_eq!(first["photos"].as_array().unwrap().len(), 24);
    assert_eq!(first["has_more"], true);
    assert_eq!(first["photos"][0]["size"], image.len());
    assert!(
        first["photos"][0]["url"]
            .as_str()
            .unwrap()
            .starts_with("/powpow/photos/")
    );
    let second = request(
        &app,
        "GET",
        "/api/markdown/gallery?offset=24",
        Some(&cookie),
        serde_json::Value::Null,
    )
    .await;
    let second: serde_json::Value = serde_json::from_str(&response_text(second).await?)?;
    assert_eq!(second["photos"].as_array().unwrap().len(), 1);
    assert_eq!(second["has_more"], false);
    assert!(
        !first["photos"]
            .as_array()
            .unwrap()
            .iter()
            .any(|photo| photo["id"] == second["photos"][0]["id"])
    );
    let photo_id = first["photos"][0]["id"].as_str().unwrap();
    let path = format!("/api/markdown/gallery/{photo_id}");
    let response = request(&app, "POST", &path, Some(&cookie), serde_json::Value::Null).await;
    assert_eq!(response.status(), StatusCode::CREATED);
    let imported: serde_json::Value = serde_json::from_str(&response_text(response).await?)?;
    database::delete_photo(&state.db, uuid::Uuid::parse_str(photo_id)?).await?;
    let saved = database::get_content_image(
        &state.db,
        uuid::Uuid::parse_str(imported["id"].as_str().unwrap())?,
    )
    .await?
    .unwrap();
    assert_eq!(saved.data, image);
    assert_eq!(saved.content_type, "image/png");
    assert_eq!(
        request(&app, "POST", &path, Some(&cookie), serde_json::Value::Null)
            .await
            .status(),
        StatusCode::NOT_FOUND
    );
    let mut oversized = image;
    oversized.resize(crate::markdown::MAX_IMAGE_BYTES, 0);
    let photo = database::create_photo(&state.db, oversized, "image/png".into(), person.id).await?;
    assert_eq!(
        request(
            &app,
            "POST",
            &format!("/api/markdown/gallery/{}", photo.id),
            Some(&cookie),
            serde_json::Value::Null
        )
        .await
        .status(),
        StatusCode::PAYLOAD_TOO_LARGE
    );
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM content_images")
        .fetch_one(&state.db)
        .await?;
    assert_eq!(count, 1, "oversized gallery copies must not be stored");
    Ok(())
}
