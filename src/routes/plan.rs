//! Plan des pistes en 3D (jeu de Saint-Hilaire) et état public des équipements.
//!
//! Le jeu est un site statique servi depuis `PLAN_DIRECTORY` sous `/plan/`.
//! Il lit l'état des pistes et des téléskis sur `/api/equipments`.

use std::path::{Component, Path, PathBuf};

use axum::{
    Json,
    body::Body,
    extract::{Path as UrlPath, State},
    http::{HeaderMap, HeaderValue, Method, StatusCode, header},
    response::{IntoResponse, Redirect, Response},
};
use serde::Serialize;
use tokio_util::io::ReaderStream;
use tracing::error;

use crate::{AppState, database, get_prefix, models::PisteDifficulty};

/// Une ligne de l'état public : rien d'autre que ce que la page d'accueil affiche déjà.
#[derive(Debug, Serialize)]
pub struct PublicEquipment {
    pub name: String,
    /// `ski-slope` ou `ski-tow`.
    #[serde(rename = "type")]
    pub kind: String,
    /// `open`, `partial` ou `closed`.
    pub status: String,
    /// `green`, `blue`, `red`, `black`, ou `null` si non renseignée.
    pub difficulty: Option<&'static str>,
}

/// `GET /api/equipments` : état d'ouverture des pistes et des téléskis.
pub async fn equipments(State(state): State<AppState>) -> Response {
    match database::get_all_equipments(&state.db).await {
        Ok(list) => {
            let body: Vec<PublicEquipment> = list
                .into_iter()
                .map(|e| PublicEquipment {
                    name: e.name,
                    kind: e.kind.to_string(),
                    status: e.status.to_string(),
                    difficulty: e.difficulty.map(|difficulty| match difficulty {
                        PisteDifficulty::Verte => "green",
                        PisteDifficulty::Bleue => "blue",
                        PisteDifficulty::Rouge => "red",
                        PisteDifficulty::Noire => "black",
                    }),
                })
                .collect();
            ([(header::CACHE_CONTROL, "public, max-age=60")], Json(body)).into_response()
        }
        Err(e) => {
            error!("Error listing equipments: {e}");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

/// `GET /plan` : les chemins relatifs du jeu exigent la barre finale.
pub async fn redirect(headers: HeaderMap) -> Redirect {
    Redirect::permanent(&format!("{}/plan/", get_prefix(&headers)))
}

/// `GET /plan/` : page d'accueil du jeu.
pub async fn index(State(state): State<AppState>, method: Method) -> Response {
    serve(&state, "index.html", &method).await
}

/// `GET /plan/{*path}` : fichiers du jeu.
pub async fn asset(
    State(state): State<AppState>,
    UrlPath(path): UrlPath<String>,
    method: Method,
) -> Response {
    serve(&state, &path, &method).await
}

/// Refuse tout ce qui pourrait sortir du dossier : `..`, chemins absolus, fichiers cachés.
fn safe_relative(path: &str) -> Option<PathBuf> {
    let path = Path::new(path);
    let mut clean = PathBuf::new();
    for part in path.components() {
        match part {
            Component::Normal(name) if !name.to_string_lossy().starts_with('.') => clean.push(name),
            _ => return None,
        }
    }
    (!clean.as_os_str().is_empty()).then_some(clean)
}

fn content_type(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
    {
        "html" => "text/html; charset=utf-8",
        "js" => "application/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" => "application/json",
        "txt" => "text/plain; charset=utf-8",
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "woff2" => "font/woff2",
        "gz" => "application/gzip",
        _ => "application/octet-stream",
    }
}

async fn serve(state: &AppState, path: &str, method: &Method) -> Response {
    let Some(root) = state.config.plan_directory.as_ref() else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let Some(relative) = safe_relative(path) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let root = root.clone();
    let file_path = relative.clone();
    let Ok(Ok(file)) = tokio::task::spawn_blocking(move || open_asset(&root, &file_path)).await
    else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let file = tokio::fs::File::from_std(file);
    let Ok(meta) = file.metadata().await else {
        return StatusCode::NOT_FOUND.into_response();
    };
    if !meta.is_file() {
        return StatusCode::NOT_FOUND.into_response();
    }
    let kind = content_type(&relative);
    // Les pages HTML et les scripts changent avec le jeu ; les données lourdes, rarement.
    let cache = if kind.starts_with("text/html") {
        "no-cache"
    } else if matches!(
        relative.extension().and_then(|e| e.to_str()),
        Some("js" | "css" | "json")
    ) {
        "public, max-age=3600"
    } else {
        "public, max-age=86400"
    };
    let mut response = if *method == Method::HEAD {
        Response::new(Body::empty())
    } else {
        Response::new(Body::from_stream(ReaderStream::new(file)))
    };
    let headers = response.headers_mut();
    headers.insert(header::CONTENT_TYPE, HeaderValue::from_static(kind));
    headers.insert(header::CONTENT_LENGTH, HeaderValue::from(meta.len()));
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static(cache));
    response
}

/// Walk from an open root directory, refusing symlinks in every component.
/// Relative descriptor-based opens also prevent a directory/symlink swap from
/// redirecting a request outside the root between checking and opening a file.
fn open_asset(root: &Path, relative: &Path) -> std::io::Result<std::fs::File> {
    use rustix::fs::{Mode, OFlags, openat};

    let mut file = std::fs::File::open(root)?;
    let mut parts = relative.iter().peekable();
    while let Some(part) = parts.next() {
        // NONBLOCK avoids waiting forever on a FIFO before the regular-file check.
        let mut flags = OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NOFOLLOW | OFlags::NONBLOCK;
        if parts.peek().is_some() {
            flags |= OFlags::DIRECTORY;
        }
        file = openat(&file, part, flags, Mode::empty())?.into();
    }
    Ok(file)
}

#[cfg(test)]
mod tests {
    use super::safe_relative;
    use std::path::PathBuf;

    #[test]
    fn plan_paths_stay_inside_the_directory() {
        assert_eq!(
            safe_relative("js/ride.js"),
            Some(PathBuf::from("js/ride.js"))
        );
        assert_eq!(
            safe_relative("assets/hilaire.gz"),
            Some(PathBuf::from("assets/hilaire.gz"))
        );
        for bad in [
            "",
            "../secret",
            "js/../../etc/passwd",
            "/etc/passwd",
            ".git/config",
            "js/.env",
        ] {
            assert_eq!(safe_relative(bad), None, "{bad}");
        }
    }
}
