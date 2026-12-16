use axum::{
    Form,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Redirect, Response},
};
use serde::Deserialize;
use uuid::Uuid;

use crate::{
    AppState,
    auth::RequireAdmin,
    database::season_passes::review::{self, Error},
    get_prefix,
    season_passes::ResolveRecipient,
    templates,
};

#[derive(Default, Deserialize)]
pub struct Search {
    #[serde(default)]
    q: String,
}

fn failure(error: &Error, prefix: &str, id: Uuid) -> Response {
    let (status, message) = match error {
        Error::NotFound => (StatusCode::NOT_FOUND, error.to_string()),
        Error::Stale => (StatusCode::CONFLICT, error.to_string()),
        Error::Invalid(_) => (StatusCode::BAD_REQUEST, error.to_string()),
        Error::Internal(_) | Error::Database(_) => {
            tracing::error!(%error, "Cannot resolve season pass recipient");
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                "Impossible de rapprocher le forfait. Réessayez.".into(),
            )
        }
    };
    (
        status,
        templates::season_pass_review_error(prefix, id, &message),
    )
        .into_response()
}

pub async fn page(
    RequireAdmin(_actor): RequireAdmin,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Query(search): Query<Search>,
    headers: HeaderMap,
) -> Response {
    let prefix = get_prefix(&headers);
    let result = async {
        let pass = review::get(&mut *state.db.acquire().await?, id).await?;
        let candidates = review::candidates(&state.db, &pass, &search.q).await?;
        Ok::<_, Error>(templates::season_pass_review(
            &prefix,
            &pass,
            &candidates,
            &search.q,
        ))
    }
    .await;
    match result {
        Ok(markup) => ([(header::CACHE_CONTROL, "private, no-store")], markup).into_response(),
        Err(error) => failure(&error, &prefix, id),
    }
}

pub async fn resolve(
    RequireAdmin(actor): RequireAdmin,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
    Form(request): Form<ResolveRecipient>,
) -> Response {
    let prefix = get_prefix(&headers);
    match review::resolve(&state.db, id, request, &actor).await {
        Ok(_) => Redirect::to(&format!("{prefix}/today#season-pass-recipients")).into_response(),
        Err(error) => failure(&error, &prefix, id),
    }
}
