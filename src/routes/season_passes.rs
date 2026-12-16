use axum::{
    Json,
    extract::{Path, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::Deserialize;
use uuid::Uuid;

use crate::{
    AppState,
    auth::{RequireAdmin, RequireCashier, RequireStaff},
    database::season_passes as store,
};

pub mod recipients;

pub async fn list(
    RequireStaff(staff): RequireStaff,
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Response {
    let season = crate::get_current_season();
    match tokio::try_join!(
        store::for_season(&state.db, season),
        crate::auth::can_handle_cash(&state, &staff),
    ) {
        Ok((passes, can_handle_cash)) => (
            [(header::CACHE_CONTROL, "private, no-store")],
            crate::templates::pass_recipients(
                &crate::get_prefix(&headers),
                &passes,
                season,
                can_handle_cash,
                staff.is_admin || staff.is_god,
            ),
        )
            .into_response(),
        Err(error) => {
            tracing::error!(%error, "Cannot load season passes");
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                "Impossible de charger les forfaits.",
            )
                .into_response()
        }
    }
}

#[derive(Deserialize)]
pub struct CampaignRequest {
    season: i16,
    url: String,
}

fn failure(error: &anyhow::Error) -> Response {
    if error.is::<store::CampaignInUse>() {
        return (
            StatusCode::CONFLICT,
            Json(serde_json::json!({"error": error.to_string()})),
        )
            .into_response();
    }
    let (status, message) = match error.downcast_ref::<sqlx::Error>() {
        Some(sqlx::Error::RowNotFound) => (StatusCode::NOT_FOUND, "Campagne introuvable."),
        Some(sqlx::Error::Database(db)) if db.is_unique_violation() => {
            (StatusCode::CONFLICT, "Cette campagne est déjà configurée.")
        }
        Some(sqlx::Error::Database(db))
            if db.is_foreign_key_violation() || db.code().as_deref() == Some("23001") =>
        {
            (
                StatusCode::CONFLICT,
                "Cette campagne contient des forfaits et ne peut pas être supprimée.",
            )
        }
        _ => {
            tracing::error!(%error, "Season pass operation failed");
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                "Impossible d'enregistrer les forfaits.",
            )
        }
    };
    (status, Json(serde_json::json!({"error": message}))).into_response()
}

async fn save(
    state: &AppState,
    actor: &crate::models::Staff,
    id: Option<Uuid>,
    request: CampaignRequest,
) -> Response {
    if !(2000..=9999).contains(&request.season) {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": "La saison doit être comprise entre 2000 et 9999."})),
        )
            .into_response();
    }
    let source = match crate::season_passes::campaign_source(
        &request.url,
        &state.config.helloasso_association_slug,
    ) {
        Ok(source) => source,
        Err(error) => {
            return (
                StatusCode::BAD_REQUEST,
                Json(serde_json::json!({"error": error})),
            )
                .into_response();
        }
    };
    match store::save_campaign(&state.db, id, request.season, &source, actor).await {
        Ok(id) => Json(serde_json::json!({"id": id})).into_response(),
        Err(error) => failure(&error),
    }
}

pub async fn create(
    RequireAdmin(actor): RequireAdmin,
    State(state): State<AppState>,
    Json(request): Json<CampaignRequest>,
) -> Response {
    save(&state, &actor, None, request).await
}

pub async fn update(
    RequireAdmin(actor): RequireAdmin,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(request): Json<CampaignRequest>,
) -> Response {
    save(&state, &actor, Some(id), request).await
}

pub async fn delete(
    RequireAdmin(actor): RequireAdmin,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Response {
    match store::delete_campaign(&state.db, id, &actor).await {
        Ok(true) => Json(serde_json::json!({"success": true})).into_response(),
        Ok(false) => StatusCode::NOT_FOUND.into_response(),
        Err(error) => failure(&error),
    }
}

#[derive(Deserialize)]
pub struct PrintedRequest {
    printed: bool,
}

pub async fn set_printed(
    RequireCashier(actor): RequireCashier,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(request): Json<PrintedRequest>,
) -> Response {
    match store::set_printed(
        &state.db,
        id,
        crate::get_current_season(),
        request.printed,
        &actor,
    )
    .await
    {
        Ok(true) => Json(serde_json::json!({"printed": request.printed})).into_response(),
        Ok(false) => (
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({"error": "Forfait actif introuvable pour cette saison."})),
        )
            .into_response(),
        Err(error) => failure(&error),
    }
}
