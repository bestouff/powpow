use super::*;
use axum::extract::ConnectInfo;
use std::net::SocketAddr;

async fn search(app: &Router, peer: &str, forwarded: &str, query: &str) -> Response {
    app.clone()
        .oneshot(
            Request::builder()
                .uri(format!(
                    "/api/staff/search?{}",
                    serde_urlencoded::to_string([("q", query)]).unwrap()
                ))
                .extension(ConnectInfo(peer.parse::<SocketAddr>().unwrap()))
                .header("x-forwarded-for", forwarded)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap()
}

#[sqlx::test]
#[ignore = "requires DATABASE_URL pointing to PostgreSQL"]
async fn staff_search_limits_direct_requests_and_ignores_spoofed_headers(
    pool: PgPool,
) -> anyhow::Result<()> {
    let app = build_router(state(pool.clone()));
    sqlx::query("INSERT INTO staff (first_name, last_name, email, comment) VALUES ('Élodie', 'Martin', 'elodie@example.org', '')")
        .execute(&pool).await?;
    for attempt in 0..9 {
        let response = search(
            &app,
            &format!("192.0.2.1:{}", 1000 + attempt),
            &format!("198.51.100.{attempt}"),
            "elodie",
        )
        .await;
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(response.headers()["cache-control"], "no-store");
        let results: serde_json::Value = serde_json::from_str(&response_text(response).await?)?;
        assert_eq!(results.as_array().unwrap().len(), 1);
        assert_eq!(results[0]["first_name"], "Élodie");
        assert_eq!(results[0].as_object().unwrap().len(), 3);
        assert!(results[0].get("email").is_none());
    }
    // A blocked request must be rejected before touching the database.
    pool.close().await;
    for attempt in 10..=21 {
        let response = search(&app, "192.0.2.1:9000", "203.0.113.99", "martin").await;
        assert_eq!(response.status(), StatusCode::TOO_MANY_REQUESTS);
        assert_eq!(response.headers()["cache-control"], "no-store");
        let retry: u64 = response.headers()["retry-after"].to_str()?.parse()?;
        let duration = match attempt {
            10..=14 => 3600,
            15..=19 => 86_400,
            _ => 604_800,
        };
        assert!(
            (duration - 60..=duration).contains(&retry),
            "attempt {attempt}: {retry}"
        );
        let body = response_text(response).await?;
        let data: serde_json::Value = serde_json::from_str(&body)?;
        assert_eq!(data["reason"], "client");
        assert!(body.contains("Trop de recherches"));
        assert!(!body.contains("Élodie"));
    }
    Ok(())
}

#[sqlx::test]
#[ignore = "requires DATABASE_URL pointing to PostgreSQL"]
async fn staff_search_trusts_only_the_verified_proxy_chain(pool: PgPool) -> anyhow::Result<()> {
    let app = build_router(state(pool));
    for attempt in 0..9 {
        let response = search(
            &app,
            "127.0.0.1:1000",
            &format!("203.0.113.{attempt}, 192.0.2.1"),
            "nobody",
        )
        .await;
        assert_eq!(response.status(), StatusCode::OK);
    }
    assert_eq!(
        search(&app, "127.0.0.1:1001", "203.0.113.99, 192.0.2.1", "nobody")
            .await
            .status(),
        StatusCode::TOO_MANY_REQUESTS
    );
    assert_eq!(
        search(&app, "127.0.0.1:1001", "192.0.2.2", "nobody")
            .await
            .status(),
        StatusCode::OK
    );
    assert_eq!(
        search(&app, "192.0.2.3:1001", "192.0.2.1", "nobody")
            .await
            .status(),
        StatusCode::OK
    );
    Ok(())
}

#[sqlx::test]
#[ignore = "requires DATABASE_URL pointing to PostgreSQL"]
async fn staff_search_requires_literal_unicode_queries_and_caps_results(
    pool: PgPool,
) -> anyhow::Result<()> {
    let app = build_router(state(pool.clone()));
    for number in 0..12 {
        sqlx::query("INSERT INTO staff (first_name, last_name, email, comment) VALUES ('Élodie', $1, '', '')")
            .bind(format!("Martin{number:02}")).execute(&pool).await?;
    }
    for (index, query) in [
        "    ",
        " éé ",
        "ééé",
        "\u{0301}\u{0301}\u{0301}\u{0301}",
        "el\u{0301}\u{0301}",
        "%%%%",
        "____",
        "％％％％",
        "M%rtin",
        "M_rtin",
        &"a".repeat(101),
    ]
    .into_iter()
    .enumerate()
    {
        let response = search(&app, &format!("192.0.2.{index}:1000"), "", query).await;
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(response_text(response).await?, "[]", "query: {query}");
    }
    let response = search(&app, "192.0.2.1:1000", "", "  ELODIE  ").await;
    let results: serde_json::Value = serde_json::from_str(&response_text(response).await?)?;
    assert_eq!(results.as_array().unwrap().len(), 10);
    assert_eq!(results[0]["last_name"], "Martin00");
    assert_eq!(results[9]["last_name"], "Martin09");
    sqlx::query(r"INSERT INTO staff (first_name, last_name, email, comment) VALUES ('Test', 'A%_\B', '', '')")
        .execute(&pool).await?;
    let response = search(&app, "192.0.2.1:1000", "", r"A%_\B").await;
    let results: serde_json::Value = serde_json::from_str(&response_text(response).await?)?;
    assert_eq!(results.as_array().unwrap().len(), 1);
    assert_eq!(results[0]["last_name"], r"A%_\B");
    Ok(())
}
