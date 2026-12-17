use axum::{
    Json,
    extract::{Multipart, Path, Query, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use serde::Deserialize;

use super::content::ALLOWED_IMAGE_TYPES;
use crate::{AppState, auth::RequireAdmin, database, get_prefix, markdown::MAX_IMAGE_BYTES};

fn error(status: StatusCode, message: &str) -> Response {
    (status, Json(serde_json::json!({"error": message}))).into_response()
}

fn database_error(error: &anyhow::Error) -> Response {
    tracing::error!(%error, "Markdown editor database operation failed");
    self::error(
        StatusCode::INTERNAL_SERVER_ERROR,
        "Impossible d’accéder aux images. Réessayez dans quelques instants.",
    )
}

#[derive(Deserialize)]
pub struct PreviewRequest {
    body: String,
}

pub async fn preview(
    RequireAdmin(_): RequireAdmin,
    headers: HeaderMap,
    Json(request): Json<PreviewRequest>,
) -> Response {
    Json(serde_json::json!({
        "html": crate::markdown::render(&request.body, &get_prefix(&headers)),
    }))
    .into_response()
}

fn image_response(id: uuid::Uuid, filename: &str) -> Response {
    (
        StatusCode::CREATED,
        Json(serde_json::json!({
            "id": id,
            "url": format!("/content-images/{id}"),
            "filename": filename,
        })),
    )
        .into_response()
}

/// Upload one inline image, independently of saving the containing draft.
pub async fn upload_image(
    RequireAdmin(_): RequireAdmin,
    State(state): State<AppState>,
    mut multipart: Multipart,
) -> Response {
    let mut image = None;
    loop {
        let mut field = match multipart.next_field().await {
            Ok(Some(field)) => field,
            Ok(None) => break,
            Err(e) => {
                return error(
                    e.status(),
                    "Envoi incomplet ou trop volumineux. Réduisez l’image à moins de 1 Mo.",
                );
            }
        };
        if field.name() != Some("image") {
            continue;
        }
        if image.is_some() {
            return error(StatusCode::BAD_REQUEST, "Envoyez une image à la fois.");
        }
        let filename = field.file_name().unwrap_or("image").to_owned();
        let mut data = Vec::new();
        loop {
            match field.chunk().await {
                Ok(Some(chunk)) => {
                    if data.len() + chunk.len() >= MAX_IMAGE_BYTES {
                        return error(
                            StatusCode::PAYLOAD_TOO_LARGE,
                            "Réduisez l’image à moins de 1 Mo avant de l’envoyer.",
                        );
                    }
                    data.extend_from_slice(&chunk);
                }
                Ok(None) => break,
                Err(e) => {
                    return error(
                        e.status(),
                        "Impossible de lire l’image envoyée. Elle doit faire moins de 1 Mo.",
                    );
                }
            }
        }
        let Ok(format) = image::guess_format(&data) else {
            return error(
                StatusCode::BAD_REQUEST,
                "Le fichier n’est pas une image reconnue.",
            );
        };
        let mime = format.to_mime_type();
        if !ALLOWED_IMAGE_TYPES.contains(&mime) {
            return error(
                StatusCode::BAD_REQUEST,
                "Formats acceptés : JPEG, PNG, GIF, WebP, AVIF.",
            );
        }
        image = Some((data, mime, filename));
    }
    let Some((data, mime, filename)) = image else {
        return error(StatusCode::BAD_REQUEST, "Choisissez une image à envoyer.");
    };
    match database::create_content_image(&state.db, data, mime, &filename).await {
        Ok(id) => image_response(id, &filename),
        Err(e) => database_error(&e),
    }
}

#[derive(Default, Deserialize)]
pub struct GalleryQuery {
    #[serde(default)]
    offset: u32,
}

pub async fn gallery(
    RequireAdmin(_): RequireAdmin,
    headers: HeaderMap,
    State(state): State<AppState>,
    Query(query): Query<GalleryQuery>,
) -> Response {
    const PAGE_SIZE: usize = 24;
    let photos = match database::get_editor_photos(&state.db, query.offset, 25).await {
        Ok(photos) => photos,
        Err(e) => return database_error(&e),
    };
    let has_more = photos.len() > PAGE_SIZE;
    let prefix = get_prefix(&headers);
    let photos: Vec<_> = photos
        .into_iter()
        .take(PAGE_SIZE)
        .map(|(id, photographer, date, size)| {
            serde_json::json!({
                "id": id,
                "url": format!("{prefix}/photos/{id}"),
                "caption": format!("Photo de {photographer} — {}", date.format("%d/%m/%Y")),
                "size": size,
            })
        })
        .collect();
    Json(serde_json::json!({"photos": photos, "has_more": has_more})).into_response()
}

/// Keep an independent CMS copy so removing a gallery photo cannot break a draft.
pub async fn import_photo(
    RequireAdmin(_): RequireAdmin,
    State(state): State<AppState>,
    Path(id): Path<uuid::Uuid>,
) -> Response {
    let photo = match database::get_photo_by_id(&state.db, id).await {
        Ok(Some(photo)) => photo,
        Ok(None) => {
            return error(
                StatusCode::NOT_FOUND,
                "Cette photo n’est plus dans la galerie.",
            );
        }
        Err(e) => return database_error(&e),
    };
    if !ALLOWED_IMAGE_TYPES.contains(&photo.mime_type.as_str()) {
        return error(
            StatusCode::BAD_REQUEST,
            "Ce fichier n’est pas une image compatible.",
        );
    }
    if photo.data.len() >= MAX_IMAGE_BYTES {
        return error(
            StatusCode::PAYLOAD_TOO_LARGE,
            "Réduisez cette photo à moins de 1 Mo avant de l’insérer.",
        );
    }
    let filename = format!("photo-{id}");
    match database::create_content_image(&state.db, photo.data, &photo.mime_type, &filename).await {
        Ok(id) => image_response(id, &filename),
        Err(e) => database_error(&e),
    }
}
