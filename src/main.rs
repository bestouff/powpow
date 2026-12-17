#![allow(clippy::too_many_lines)]

use axum::{
    Json, Router,
    http::{HeaderMap, StatusCode},
    response::Response,
    routing::{delete, get, post},
};
use axum_extra::extract::cookie::{Key, SignedCookieJar};
use chrono::Datelike;
use sqlx::PgPool;
use std::collections::HashMap;
use tracing::{error, info, warn};

mod auth;
mod auto_import;
mod auto_import_replay;
mod calendar_feed;
mod config;
mod database;
mod dicton;
mod email_change;
mod email_recipients;
mod forecast;
mod helloasso;
#[cfg(test)]
mod http_tests;
mod mailchimp;
mod manual_import;
mod markdown;
mod meteo;
mod models;
mod news;
mod personal_email;
mod planning_pdf;
mod public_http;
mod qualifications;
mod rate_limit;
mod routes;
mod season_passes;
mod templates;
mod trail_map;
mod webcam;

use config::AppConfig;
use helloasso::HelloAssoClient;
use mailchimp::MailchimpClient;

pub(crate) const POWPOW_CSS: &str = concat!(
    include_str!("../static/powpow.css"),
    "\n",
    include_str!("../static/tutorial.css"),
    "\n",
    include_str!("../static/markdown-editor.css")
);
pub(crate) const POWPOW_JS: &str = concat!(
    include_str!("../static/powpow.js"),
    "\n",
    include_str!("../static/tutorial.js"),
    "\n",
    include_str!("../static/markdown-images.js"),
    "\n",
    include_str!("../static/markdown-editor.js")
);

/// Extract the URL prefix from `X-Forwarded-Prefix` header.
///
/// Only characters safe for a URL path segment (`a-z A-Z 0-9 / _ - .`) are
/// accepted; anything else causes the header to be ignored (returns `""`).
/// This prevents injection when the value is interpolated into HTML or JS.
pub(crate) fn get_prefix(headers: &HeaderMap) -> String {
    headers
        .get("X-Forwarded-Prefix")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.trim_end_matches('/'))
        .filter(|s| {
            s.starts_with('/')
                && !s.starts_with("//")
                && !s.split('/').any(|segment| matches!(segment, "." | ".."))
                && s.bytes().all(|b| {
                    b.is_ascii_alphanumeric() || b == b'/' || b == b'_' || b == b'-' || b == b'.'
                })
        })
        .map_or_else(String::new, String::from)
}

/// Middleware that adds security response headers (CSP, X-Content-Type-Options,
/// X-Frame-Options, Referrer-Policy).
async fn security_headers(
    request: axum::extract::Request,
    next: axum::middleware::Next,
) -> Response {
    let mut response = next.run(request).await;
    let h = response.headers_mut();
    h.insert(
        axum::http::header::HeaderName::from_static("content-security-policy"),
        axum::http::header::HeaderValue::from_static(
            "default-src 'self'; \
             script-src 'self' 'unsafe-inline' https://cdn.jsdelivr.net; \
             style-src 'self' 'unsafe-inline' https://cdn.jsdelivr.net; \
             img-src 'self' data: blob:; \
             font-src 'self' https://cdn.jsdelivr.net; \
             frame-ancestors 'none'; \
             base-uri 'self'; \
             form-action 'self'",
        ),
    );
    h.insert(
        axum::http::header::HeaderName::from_static("x-content-type-options"),
        axum::http::header::HeaderValue::from_static("nosniff"),
    );
    h.insert(
        axum::http::header::HeaderName::from_static("x-frame-options"),
        axum::http::header::HeaderValue::from_static("DENY"),
    );
    h.entry(axum::http::header::REFERRER_POLICY).or_insert(
        axum::http::header::HeaderValue::from_static("strict-origin-when-cross-origin"),
    );
    response
}

#[derive(Clone)]
pub struct AppState {
    pub forecast: forecast::Cache,
    pub webcam: webcam::Store,
    pub webcam_sun: webcam::sun::Cache,
    pub mail_limits: std::sync::Arc<rate_limit::RateLimits>,
    pub search_limits: std::sync::Arc<rate_limit::SearchLimits>,
    pub db: PgPool,
    pub helloasso_client: HelloAssoClient,
    pub mailchimp_client: MailchimpClient,
    pub config: AppConfig,
    pub cookie_key: Key,
    pub gmail_client: Option<std::sync::Arc<gmail::GmailClient>>,
    pub sync_in_progress: std::sync::Arc<std::sync::atomic::AtomicBool>,
    pub mailchimp_sync_in_progress: std::sync::Arc<std::sync::atomic::AtomicBool>,
    pub mailchimp_sync_progress: mailchimp::SyncProgressHandle,
    /// Pending (debounced) sync: its task handle and the trigger used to cancel
    /// the delay when another sync is armed or run.
    pub mailchimp_sync_pending: mailchimp::PendingSync,
}

impl axum::extract::FromRef<AppState> for Key {
    fn from_ref(state: &AppState) -> Self {
        state.cookie_key.clone()
    }
}

pub(crate) type Season = i16;

#[must_use]
pub(crate) fn get_current_season() -> Season {
    get_season_for(chrono::Utc::now()).expect("the current season fits PostgreSQL smallint")
}

pub(crate) fn get_season_for(
    date: impl Datelike + Copy,
) -> Result<Season, std::num::TryFromIntError> {
    // Season runs from June to May (e.g., June 2023 - May 2024 = season 2024)
    // Payments from June onwards are for the next year's season
    Season::try_from(i64::from(date.year()) + i64::from(date.month() >= 6))
}

/// Check sync token from query param or Authorization header.
/// Returns the caller name if authorized, or an error response.
pub(crate) fn check_automation_token(
    params: &HashMap<String, String>,
    headers: &HeaderMap,
    expected_token: &str,
    label: &str,
) -> Result<String, (StatusCode, Json<serde_json::Value>)> {
    let provided = params.get("token").map(String::as_str).or_else(|| {
        headers
            .get("Authorization")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.strip_prefix("Bearer "))
    });
    match provided {
        Some(t) if !expected_token.is_empty() && t == expected_token => {
            Ok(format!("Automation ({label})"))
        }
        _ => Err((
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({"error": "Unauthorized"})),
        )),
    }
}

/// Resolve logged-in staff if they are an admin.
pub(crate) async fn resolve_staff_if_admin(
    jar: &SignedCookieJar,
    state: &AppState,
) -> Option<models::Staff> {
    let session_id = jar
        .get(auth::SESSION_COOKIE)
        .and_then(|c| c.value().parse::<uuid::Uuid>().ok())?;
    let staff = database::get_session_staff(&state.db, session_id)
        .await
        .ok()??;
    if staff.is_admin || staff.is_god {
        Some(staff)
    } else {
        None
    }
}

pub(crate) async fn resolve_staff_if_god(
    jar: &SignedCookieJar,
    state: &AppState,
) -> Option<models::Staff> {
    let session_id = jar
        .get(auth::SESSION_COOKIE)
        .and_then(|c| c.value().parse::<uuid::Uuid>().ok())?;
    let staff = database::get_session_staff(&state.db, session_id)
        .await
        .ok()??;
    if staff.is_god { Some(staff) } else { None }
}

/// Standard HTML signature block for outgoing emails.
pub(crate) fn email_signature(entity: &str) -> String {
    maud::html! { p { em { "— PowPow v" (env!("CARGO_PKG_VERSION")) " pour " (entity)
    " — le gestionnaire de station qui ne dort jamais" } } }
    .into_string()
}

pub(crate) async fn send_notification_email(
    state: &AppState,
    to_addresses: &[String],
    subject: &str,
    html_body: &str,
) {
    if to_addresses.is_empty() {
        return;
    }

    let recipients = match database::get_notification_recipients(&state.db, to_addresses).await {
        Ok(recipients) => recipients,
        Err(e) => {
            warn!("Cannot resolve notification recipient names: {}", e);
            email_recipients::group_recipients(
                to_addresses.iter().map(|email| (email.as_str(), "", "")),
            )
        }
    };
    for recipient in recipients {
        let to_addr = &recipient.email;
        let recipient_name = recipient.name();
        let html_body = if recipient_name.is_empty() {
            html_body.to_string()
        } else {
            let greeting = maud::html! { p { "Bonjour " (recipient_name) "," } }.into_string();
            html_body.replacen("<p>Bonjour,</p>", &greeting, 1)
        };
        if let Err(e) =
            personal_email::send(state, to_addr, &recipient_name, subject, html_body).await
        {
            error!("Notification delivery failed for {to_addr}: {e}");
        }
    }
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let version = env!("CARGO_PKG_VERSION");
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--version" || a == "-V") {
        println!("powpow {version}");
        return Ok(());
    }
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!(
            "powpow {version}\n\nUSAGE:\n    powpow [OPTIONS]\n\nOPTIONS:\n    -h, --help     Print help information\n    -V, --version  Print version information\n    --sync-meteo   Apply migrations, import the latest weather observation, and exit\n    --replay-auto-imports  Read-only replay of historical imports (no migrations, emails or imports)\n    --replay-auto-imports-stdin  Replay a JSON snapshot from stdin without accessing the database"
        );
        return Ok(());
    }
    if args.iter().any(|arg| arg == "--replay-auto-imports-stdin") {
        return auto_import_replay::run_from_stdin();
    }

    // Initialize tracing with a default of `info` level when RUST_LOG is not set
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    // Load configuration: try /etc/powpow.conf first, then .env as fallback
    dotenvy::from_path("/etc/powpow.conf").ok();
    dotenvy::dotenv().ok();
    let config = AppConfig::from_env()?;

    // Setup database
    let db = database::setup_database(&config.database_url).await?;
    if args.iter().any(|arg| arg == "--replay-auto-imports") {
        return auto_import_replay::run(&db).await;
    }
    let migrations_applied = database::run_migrations(&db).await?;

    let meteo_client = config.meteo.clone().map(meteo::Client::new).transpose()?;
    if args.iter().any(|arg| arg == "--sync-meteo") {
        let mut client = meteo_client.ok_or_else(|| anyhow::anyhow!(
            "Configure METEO_FRANCE_STATION_ID and METEO_FRANCE_APPLICATION_ID or METEO_FRANCE_TOKEN before importing weather"
        ))?;
        let rows = meteo::sync(&db, &mut client).await?;
        info!(station_id = %client.station_id(), rows, "Météo-France observations imported");
        return Ok(());
    }

    // Audit: log application startup with version
    let _ = database::insert_audit(
        &db,
        None,
        "Système",
        "Démarrage application",
        &format!("PowPow v{version}"),
    )
    .await;

    // Audit: log database migrations if any were applied
    if migrations_applied > 0 {
        let _ = database::insert_audit(
            &db,
            None,
            "Système",
            "Migrations base de données",
            &format!("{migrations_applied} migration(s) appliquée(s)"),
        )
        .await;
    }

    // Clone config for AppState before partial moves
    let app_config = config.clone();

    // Setup HelloAsso client
    let helloasso_client = HelloAssoClient::new(
        config.helloasso_client_id,
        config.helloasso_client_secret,
        config.helloasso_association_slug,
    );

    // Setup Mailchimp client
    let mailchimp_client = MailchimpClient::new(
        config.mailchimp_api_key,
        config.mailchimp_server_prefix,
        config.mailchimp_list_id,
        config.mailchimp_from_name,
        config.mailchimp_from_email,
    );
    if mailchimp_client.is_configured() {
        info!("Mailchimp client configured");
    } else {
        warn!("Mailchimp client not configured (set MAILCHIMP_* env vars)");
    }

    // Build cookie signing key from secret (or generate a random one if not configured)
    let cookie_key = if app_config.cookie_secret.len() >= 64 {
        Key::from(app_config.cookie_secret.as_bytes())
    } else {
        if app_config.cookie_secret.is_empty() {
            warn!(
                "COOKIE_SECRET not configured - generating a random key (sessions won't survive restarts)"
            );
        } else {
            warn!("COOKIE_SECRET too short (need >= 64 chars) - generating a random key");
        }
        Key::generate()
    };

    let gmail_client = if !app_config.gmail_access_token.is_empty()
        && !app_config.gmail_refresh_token.is_empty()
    {
        let client = gmail::GmailClient::with_auth(gmail::GmailAuth::oauth2(
            &app_config.gmail_access_token,
            &app_config.gmail_refresh_token,
            Some(Box::new(|data: httpclient::oauth2::RefreshData| {
                info!(
                    "Gmail OAuth token refreshed (expires_in={}s, new_refresh_token={})",
                    data.expires_in,
                    data.refresh_token.is_some()
                );
            })),
        ));
        info!("Gmail client initialized with OAuth2");
        Some(std::sync::Arc::new(client))
    } else {
        warn!("Gmail client not configured (missing GMAIL_ACCESS_TOKEN or GMAIL_REFRESH_TOKEN)");
        None
    };

    let listen_address = app_config.listen_address.clone();
    let webcam = webcam::Store::open(
        app_config.webcam.directory.clone(),
        app_config.webcam.ftps.is_some() || app_config.webcam.direct.is_some(),
        webcam::metadata::Settings::new(
            app_config.webcam.coordinates,
            &app_config.entity_name,
            &app_config.entity_email,
        ),
    )
    .await?;
    let ftps = match &app_config.webcam.ftps {
        Some(settings) => Some(webcam::ftps::Server::bind(settings, webcam.clone()).await?),
        None => None,
    };
    let direct_webcam = app_config
        .webcam
        .direct
        .clone()
        .map(webcam::direct::Fetcher::new)
        .transpose()?;

    let app_state = AppState {
        forecast: forecast::Cache::default(),
        webcam,
        webcam_sun: webcam::sun::Cache::default(),
        mail_limits: std::sync::Arc::default(),
        search_limits: std::sync::Arc::default(),
        db,
        helloasso_client,
        mailchimp_client,
        config: app_config,
        cookie_key,
        gmail_client,
        sync_in_progress: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
        mailchimp_sync_in_progress: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
        mailchimp_sync_progress: std::sync::Arc::new(tokio::sync::Mutex::new(
            mailchimp::MailchimpSyncProgress::default(),
        )),
        mailchimp_sync_pending: std::sync::Arc::new(tokio::sync::Mutex::new(None)),
    };

    // Clone state for background tasks before it moves into the router
    let state_for_weekly = app_state.clone();
    let state_for_preload = app_state.clone();

    // Pre-load the navbar content block so all pages show the logo
    if let Ok(Some(block)) = database::get_content(&app_state.db, templates::NAVBAR_SLUG).await {
        templates::set_navbar_block(Some(block));
    }

    // Pre-load the favicon content block so all pages show the favicon
    if let Ok(Some(block)) = database::get_content(&app_state.db, templates::FAVICON_SLUG).await {
        templates::set_favicon_block(Some(block));
    }

    // Pre-load footer content blocks so all pages show footer info
    if let Ok(footer_map) =
        database::get_contents_by_slugs(&app_state.db, templates::FOOTER_SLUGS).await
    {
        templates::set_footer_blocks(models::ContentMap::new(footer_map));
    }

    // Set entity name for footer and email signatures
    templates::set_entity_name(app_state.config.entity_name.clone());

    if let Some(client) = meteo_client {
        info!(station_id = %client.station_id(), "Météo-France polling enabled (every six minutes)");
        tokio::spawn(meteo::poll(app_state.db.clone(), client));
    }
    tokio::spawn(forecast::poll(app_state.forecast.clone()));
    if let Some(fetcher) = direct_webcam {
        tokio::spawn(fetcher.poll(app_state.webcam.clone()));
    }
    // Build router
    let app = build_router(app_state);
    tokio::spawn(routes::background::weekly_morning_email_loop(
        state_for_weekly,
    ));
    tokio::spawn(routes::background::daily_preload_loop(state_for_preload));
    let listener = tokio::net::TcpListener::bind(&listen_address).await?;
    info!("Server running on {listen_address}");
    tokio::select! {
        result = axum::serve(listener, app.into_make_service_with_connect_info::<std::net::SocketAddr>()).into_future() => result?,
        result = async {
            match ftps {
                Some(server) => server.run().await,
                None => std::future::pending::<anyhow::Result<()>>().await,
            }
        } => result?,
    }
    Ok(())
}

fn build_router(app_state: AppState) -> Router {
    Router::new()
        .route("/", get(routes::home::index))
        .route("/today", get(routes::today::page))
        .route("/calendar/pdf/{date}", get(routes::planning_pdf::download))
        .route("/webcam", get(routes::webcam::page))
        .route("/webcam/export", get(routes::webcam::export::page))
        .route("/webcam/export/video", get(routes::webcam::export::video))
        .route("/webcam/{filename}", get(routes::webcam::asset))
        .route("/webcam/images/{filename}", get(routes::webcam::image))
        .route("/api/webcam/latest", get(routes::webcam::latest))
        .route("/admin", get(routes::admin::admin_page_handler))
        .route("/online", get(routes::membership::list_users))
        .route("/online/{id}", get(routes::membership::get_user))
        .route("/staff", get(routes::staff::list_staff))
        .route("/person/{id}", get(routes::staff::view_person))
        .route(
            "/api/person/{id}/calendar-subscription",
            get(routes::calendar_feed::subscription)
                .post(routes::calendar_feed::create_subscription),
        )
        .route(calendar_feed::FEED_ROUTE, get(routes::calendar_feed::feed))
        .route("/api/person/{id}/role", post(routes::staff::toggle_role))
        .route(
            "/api/person/{id}/comment",
            post(routes::staff::update_comment),
        )
        .route(
            "/api/person/{id}/contact",
            post(routes::staff::update_contact),
        )
        .route(
            "/api/person/{id}/unimport/{payment_id}",
            get(routes::staff::unimport_consequences).post(routes::staff::do_unimport),
        )
        .route(
            "/api/person/{id}/delete",
            post(routes::staff::delete_person),
        )
        .route(
            "/api/person/{id}/session/{session_id}",
            delete(routes::staff::api_delete_session),
        )
        .route("/import/{item_id}", get(routes::manual_import::online_page))
        .route(
            "/cash",
            get(routes::cash::list_cash).post(routes::cash::create_cash),
        )
        .route("/cash-import/{id}", get(routes::manual_import::cash_page))
        .route(
            "/api/season-pass-campaigns",
            post(routes::season_passes::create),
        )
        .route(
            "/api/season-pass-campaigns/{id}",
            post(routes::season_passes::update).delete(routes::season_passes::delete),
        )
        .route("/api/season-passes", get(routes::season_passes::list))
        .route(
            "/season-passes/{id}/recipient",
            get(routes::season_passes::recipients::page)
                .post(routes::season_passes::recipients::resolve),
        )
        .route(
            "/api/season-passes/{id}/printed",
            post(routes::season_passes::set_printed),
        )
        .route("/api/import/staff", get(routes::manual_import::search))
        .route(
            "/api/import/online/{item_id}",
            post(routes::manual_import::online_submit),
        )
        .route(
            "/api/import/cash/{id}",
            post(routes::manual_import::cash_submit),
        )
        .route(
            "/sync",
            get(routes::sync::sync_users).post(routes::sync::sync_webhook),
        )
        .route(
            "/mailchimp",
            get(routes::mailchimp::mailchimp_page).post(routes::mailchimp::mailchimp_sync_now),
        )
        .route(
            "/mailchimp/progress",
            get(routes::mailchimp::mailchimp_progress),
        )
        .route("/backup", get(routes::admin::backup_database))
        .route("/restore", get(routes::admin::restore_page))
        .route(
            "/restore",
            post(routes::admin::restore_database)
                .layer(axum::extract::DefaultBodyLimit::max(1024 * 1024 * 1024)),
        )
        .route("/api/online", get(routes::membership::api_list_users))
        .route("/api/sync", post(routes::sync::api_sync_users))
        .route("/api/stats", get(routes::admin::api_get_stats))
        .route("/api/debug/order", get(routes::admin::debug_first_order))
        .route("/api/badge-counts", get(routes::home::api_badge_counts))
        .route(
            "/api/equipment/{id}",
            post(routes::admin::api_cycle_equipment),
        )
        .route("/calendar", get(routes::calendar::calendar_landing))
        .route("/calendar/", get(routes::calendar::calendar_landing))
        .route(
            "/api/calendar/needs",
            get(routes::calendar::api_get_needs)
                .post(routes::calendar::api_upsert_need)
                .delete(routes::calendar::api_delete_need),
        )
        .route(
            "/api/calendar/needs-by-day",
            get(routes::calendar::api_get_needs_by_day),
        )
        .route(
            "/api/calendar/need-days",
            get(routes::calendar::api_get_need_days),
        )
        .route("/calendar/{slug}", get(routes::calendar::calendar_view))
        .route(
            "/api/calendar/toggle",
            post(routes::calendar::toggle_presence_api),
        )
        .route(
            "/api/calendar/opening-day",
            post(routes::calendar::api_create_opening_day),
        )
        .route(
            "/api/calendar/opening-day/status",
            post(routes::calendar::api_update_opening_day_status),
        )
        .route(
            "/api/admin/flags",
            post(routes::admin::api_update_admin_flags),
        )
        .route("/audit", get(routes::admin::audit_page_handler))
        .route(
            "/api/admin/clear-expired-roles",
            post(routes::admin::api_clear_expired_staff_roles),
        )
        .route("/validation", get(routes::admin::validation_page_handler))
        .route(
            "/qualifications",
            get(routes::admin::qualifications_page_handler),
        )
        .route("/settings", get(routes::settings::settings_page_handler))
        .route("/api/poles", post(routes::settings::api_create_pole))
        .route(
            "/api/poles/{id}",
            post(routes::settings::api_update_pole).delete(routes::settings::api_delete_pole),
        )
        .route(
            "/api/qualifications",
            post(routes::admin::api_create_qualification),
        )
        .route(
            "/api/qualifications/{id}",
            delete(routes::admin::api_delete_qualification),
        )
        .route(
            "/api/staff-qualif",
            post(routes::admin::api_add_staff_qualif),
        )
        .route(
            "/api/staff-qualif/{id}",
            delete(routes::admin::api_delete_staff_qualif),
        )
        .route(
            "/api/my/staff-qualif",
            post(routes::staff::api_add_own_staff_qualif),
        )
        .route(
            "/api/my/staff-qualif/{id}",
            delete(routes::staff::api_delete_own_staff_qualif),
        )
        .route(
            "/api/my/email-preferences",
            post(routes::staff::api_update_own_email_preferences),
        )
        .route(
            "/api/staff-qualif/{id}/proof",
            post(routes::staff::upload_training_proof).delete(routes::staff::delete_training_proof),
        )
        .route(
            "/staff-qualif/{id}/proof",
            get(routes::staff::serve_training_proof),
        )
        .route("/login", get(routes::auth::login_page))
        .route("/login/confirm", post(routes::auth::confirm_login))
        .route(
            "/email-change",
            axum::routing::get(routes::email_change::preview).post(routes::email_change::confirm),
        )
        .route("/api/staff/search", get(routes::auth::api_search_staff))
        .route(
            "/api/staff/create-minimal",
            post(routes::staff::api_create_staff_minimal),
        )
        .route("/api/login/send", post(routes::auth::api_send_login_email))
        .route("/api/me", get(routes::auth::api_me))
        .route("/logout", get(routes::auth::logout))
        .route("/health", get(routes::home::health_check))
        .route("/contact", post(routes::home::contact_submit))
        .route("/privacy", get(routes::legal::privacy_page))
        .route("/tos", get(routes::legal::tos_page))
        .route("/photos", get(routes::photos::photo_page))
        .route("/photos/upload", post(routes::photos::upload_photo))
        .route("/photos/{id}", get(routes::photos::display_photo))
        .route("/photos/{id}/delete", post(routes::photos::delete_photo))
        .route(
            "/api/photos/{id}/frontpage",
            post(routes::photos::api_toggle_frontpage),
        )
        .route(
            "/api/photos/{id}/staff",
            post(routes::photos::api_toggle_staff),
        )
        .route("/api/photos/ids", get(routes::photos::api_photo_ids))
        .route(
            "/content-images/{id}",
            get(routes::content::serve_content_image),
        )
        .route("/news-images/{id}", get(routes::content::serve_news_image))
        .route("/admin/contents", get(routes::content::content_list))
        .route(
            "/api/markdown/preview",
            post(routes::markdown::preview)
                .layer(axum::extract::DefaultBodyLimit::max(1024 * 1024)),
        )
        .route(
            "/api/markdown/images",
            post(routes::markdown::upload_image)
                .layer(axum::extract::DefaultBodyLimit::max(2 * 1024 * 1024)),
        )
        .route("/api/markdown/gallery", get(routes::markdown::gallery))
        .route(
            "/api/markdown/gallery/{id}",
            post(routes::markdown::import_photo),
        )
        .route(
            "/admin/contents/{slug}",
            get(routes::content::content_edit).post(routes::content::content_save),
        )
        .route("/api/equipments", get(routes::plan::equipments))
        .route("/favicon.ico", get(routes::content::favicon))
        .route("/plan", get(routes::plan::redirect))
        .route("/plan/", get(routes::plan::index))
        .route("/plan/{*path}", get(routes::plan::asset))
        .route("/static/powpow.css", get(routes::legal::serve_css))
        .route("/static/powpow.js", get(routes::legal::serve_js))
        .route(
            "/static/trail-map.webp",
            get(routes::legal::serve_trail_map),
        )
        .route(
            "/static/trail-3d.js",
            get(routes::legal::serve_trail_map_3d),
        )
        .layer(axum::extract::DefaultBodyLimit::max(50 * 1024 * 1024))
        .layer(axum::middleware::from_fn_with_state(
            app_state.clone(),
            auth::membership_gate,
        ))
        .layer(axum::middleware::from_fn(security_headers))
        .with_state(app_state)
}

#[cfg(test)]
mod season_tests {
    use super::get_season_for;
    use chrono::NaiveDate;

    #[test]
    fn season_changes_on_june_first() {
        for (year, month, day, expected) in [
            (2026, 1, 1, 2026),
            (2026, 5, 31, 2026),
            (2026, 6, 1, 2027),
            (2026, 12, 31, 2027),
        ] {
            let date = NaiveDate::from_ymd_opt(year, month, day).unwrap();
            assert_eq!(get_season_for(date), Ok(expected));
            assert_eq!(
                get_season_for(date.and_hms_opt(0, 0, 0).unwrap().and_utc()),
                Ok(expected)
            );
        }
    }

    #[test]
    fn seasons_outside_smallint_are_rejected_instead_of_wrapping() {
        let last_year = i32::from(i16::MAX);
        let first_year = i32::from(i16::MIN);
        assert_eq!(
            get_season_for(NaiveDate::from_ymd_opt(last_year, 5, 31).unwrap()),
            Ok(i16::MAX)
        );
        assert_eq!(
            get_season_for(NaiveDate::from_ymd_opt(first_year, 1, 1).unwrap()),
            Ok(i16::MIN)
        );
        for (year, month, day) in [
            (last_year, 6, 1),
            (last_year + 1, 1, 1),
            (first_year - 1, 5, 31),
        ] {
            assert!(get_season_for(NaiveDate::from_ymd_opt(year, month, day).unwrap()).is_err());
        }
    }
}
