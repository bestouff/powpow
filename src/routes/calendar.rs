use axum::{
    Json,
    extract::{Query, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use axum_extra::extract::cookie::SignedCookieJar;
use maud::html;
use serde::Deserialize;
use std::collections::HashMap;
use tracing::error;

use crate::{
    AppState,
    auth::{RequireAdmin, RequireChief, RequireOperations, RequireStaff},
    database, get_prefix, models, templates,
};

#[derive(Debug, Deserialize)]
pub struct CalendarViewQuery {
    #[serde(default)]
    show_past: bool,
}

pub async fn calendar_view(
    RequireStaff(me_staff): RequireStaff,
    headers: HeaderMap,
    State(state): State<AppState>,
    axum::extract::Path(slug): axum::extract::Path<String>,
    Query(query): Query<CalendarViewQuery>,
) -> Response {
    let prefix = get_prefix(&headers);
    let me = Some(me_staff);

    // Lookup pôle by slug
    let pole = match database::get_pole_by_slug(&state.db, &slug).await {
        Ok(Some(a)) => a,
        Ok(None) => {
            return (StatusCode::NOT_FOUND, html! { p { "Pôle introuvable" } }).into_response();
        }
        Err(e) => {
            error!("Error fetching pôle: {}", e);
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                html! { p { "Error: " (e) } },
            )
                .into_response();
        }
    };

    // Fetch needs, optionally filtering to today+future only
    let today = chrono::Utc::now().date_naive();
    let needs = match database::get_needs_for_pole(&state.db, pole.id).await {
        Ok(n) => {
            if query.show_past {
                n
            } else {
                n.into_iter()
                    .filter(|need| need.day >= today)
                    .collect::<Vec<_>>()
            }
        }
        Err(e) => {
            error!("Error fetching needs: {}", e);
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                html! { p { "Error: " (e) } },
            )
                .into_response();
        }
    };

    let staff_list = match database::get_staff_for_pole(&state.db, pole.id).await {
        Ok(s) => s,
        Err(e) => {
            error!("Error fetching staff: {}", e);
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                html! { p { "Error: " (e) } },
            )
                .into_response();
        }
    };

    let all_poles = match database::get_all_poles(&state.db).await {
        Ok(a) => a,
        Err(e) => {
            error!("Error fetching pôles: {}", e);
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                html! { p { "Error: " (e) } },
            )
                .into_response();
        }
    };

    // Batch fetch presence
    let need_ids: Vec<uuid::Uuid> = needs.iter().map(|n| n.id).collect();
    let presence_rows = match database::get_presence_for_needs(&state.db, &need_ids).await {
        Ok(p) => p,
        Err(e) => {
            error!("Error fetching presence: {}", e);
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                html! { p { "Error: " (e) } },
            )
                .into_response();
        }
    };

    // Build HashMap<(need_id, staff_id), (first_half, second_half)>
    let mut presence_map = HashMap::new();
    for (need_id, staff_id, first_half, second_half) in presence_rows {
        presence_map.insert((need_id, staff_id), (first_half, second_half));
    }

    // Fetch opening day status for the days shown
    let calendar_days: Vec<chrono::NaiveDate> = needs.iter().map(|n| n.day).collect();
    let opening_days = database::get_opening_days_for_dates(&state.db, &calendar_days)
        .await
        .unwrap_or_default();

    let can_manage_presence = if let Some(viewer) = &me {
        viewer.is_admin
            || viewer.is_god
            || database::get_chief_poles(&state.db, viewer.id)
                .await
                .unwrap_or_default()
                .iter()
                .any(|managed| managed.id == pole.id)
    } else {
        false
    };
    templates::calendar(
        &pole,
        &needs,
        &staff_list,
        &presence_map,
        &all_poles,
        &prefix,
        me.as_ref(),
        can_manage_presence,
        &opening_days,
        query.show_past,
        today,
    )
    .into_response()
}

#[derive(Debug, Deserialize)]
pub struct TogglePresenceRequest {
    needs_id: uuid::Uuid,
    staff_id: uuid::Uuid,
    half: String,
    value: bool,
}

pub async fn toggle_presence_api(
    RequireStaff(me): RequireStaff,
    State(state): State<AppState>,
    Json(payload): Json<TogglePresenceRequest>,
) -> impl IntoResponse {
    // Household members have self-service rights; chiefs remain pôle-scoped.
    if payload.staff_id != me.id {
        let need = match database::get_need_by_id(&state.db, payload.needs_id).await {
            Ok(Some(need)) => need,
            Ok(None) => {
                return (
                    StatusCode::NOT_FOUND,
                    Json(serde_json::json!({"error": "Besoin introuvable"})),
                );
            }
            Err(e) => {
                error!("Error fetching need for permissions: {e}");
                return (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(serde_json::json!({"error": "Impossible de lire le besoin"})),
                );
            }
        };
        if let Err(response) =
            crate::auth::authorize_staff_management(&state, &me, payload.staff_id, Some(need.pole))
                .await
        {
            return response;
        }
    }

    match database::planning::toggle(
        &state.db,
        payload.staff_id,
        payload.needs_id,
        &payload.half,
        payload.value,
    )
    .await
    {
        Ok(update) => {
            let target_name = if payload.staff_id == me.id {
                format!("{} {}", me.first_name, me.last_name)
            } else {
                database::get_staff_by_id(&state.db, payload.staff_id)
                    .await
                    .ok()
                    .flatten()
                    .map_or_else(
                        || payload.staff_id.to_string(),
                        |s| format!("{} {}", s.first_name, s.last_name),
                    )
            };
            let _ = database::insert_audit(
                &state.db,
                Some(me.id),
                &format!("{} {}", me.first_name, me.last_name),
                "Modification présence",
                &format!(
                    "{} — {}={} (need={})",
                    target_name, payload.half, payload.value, payload.needs_id
                ),
            )
            .await;
            (
                StatusCode::OK,
                Json(serde_json::json!({
                    "success": true,
                    "first_half": update.first_half,
                    "second_half": update.second_half,
                    "filled_first": update.filled_first,
                    "filled_second": update.filled_second,
                    "first_title": templates::staffing_title(&update.need, Some(&update.registered_staff), true),
                    "second_title": templates::staffing_title(&update.need, Some(&update.registered_staff), false),
                })),
            )
        }
        Err(e) => {
            use database::planning::Error;
            let code = match &e {
                Error::InvalidHalf => StatusCode::BAD_REQUEST,
                Error::NotFound => StatusCode::NOT_FOUND,
                Error::Enrollment => StatusCode::FORBIDDEN,
                Error::Conflict(_) => StatusCode::CONFLICT,
                Error::Database(_) => {
                    error!("Cannot update presence: {e}");
                    return (
                        StatusCode::INTERNAL_SERVER_ERROR,
                        Json(serde_json::json!({"error": "Impossible de modifier la présence."})),
                    );
                }
            };
            (code, Json(serde_json::json!({"error": e.to_string()})))
        }
    }
}

// --- Opening day management (admin only) ---

#[derive(Debug, Deserialize)]
pub struct CreateOpeningDayRequest {
    day: String,
    end_day: Option<String>,
    needs: Option<Vec<models::OpeningDayNeed>>,
}

pub async fn api_create_opening_day(
    RequireAdmin(me): RequireAdmin,
    State(state): State<AppState>,
    Json(payload): Json<CreateOpeningDayRequest>,
) -> impl IntoResponse {
    let Ok(day) = chrono::NaiveDate::parse_from_str(&payload.day, "%Y-%m-%d") else {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": "Format de date invalide (YYYY-MM-DD)"})),
        );
    };

    let Ok(end_day) = chrono::NaiveDate::parse_from_str(
        payload.end_day.as_deref().unwrap_or(&payload.day),
        "%Y-%m-%d",
    ) else {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": "Format de date invalide (YYYY-MM-DD)"})),
        );
    };
    if !(0..366).contains(&(end_day - day).num_days()) {
        return (
            StatusCode::BAD_REQUEST,
            Json(
                serde_json::json!({"error": "Sélectionnez entre 1 et 366 jours consécutifs, avec la fin après le début"}),
            ),
        );
    }

    let (days_created, created_count) = match database::create_opening_days(
        &state.db,
        day,
        end_day,
        payload.needs.as_deref(),
    )
    .await
    {
        Ok(count) => count,
        Err(e) => {
            return (
                StatusCode::CONFLICT,
                Json(serde_json::json!({"error": e.to_string()})),
            );
        }
    };

    let _ = database::insert_audit(
        &state.db,
        Some(me.id),
        &format!("{} {}", me.first_name, me.last_name),
        "Jours d'ouverture créés",
        &format!("{day} au {end_day} — {days_created} jours et {created_count} besoins créés"),
    )
    .await;

    (
        StatusCode::OK,
        Json(
            serde_json::json!({"success": true, "day": payload.day, "end_day": end_day, "days_created": days_created, "needs_created": created_count}),
        ),
    )
}

#[derive(Debug, Deserialize)]
pub struct UpdateOpeningDayStatusRequest {
    day: String,
    status: String,
}

pub async fn api_update_opening_day_status(
    RequireOperations(me): RequireOperations,
    State(state): State<AppState>,
    Json(payload): Json<UpdateOpeningDayStatusRequest>,
) -> impl IntoResponse {
    let Ok(day) = chrono::NaiveDate::parse_from_str(&payload.day, "%Y-%m-%d") else {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": "Format de date invalide (YYYY-MM-DD)"})),
        );
    };

    let status = match payload.status.as_str() {
        "validated" => models::OpeningDayStatus::Validated,
        "canceled" => models::OpeningDayStatus::Canceled,
        "reserved" => models::OpeningDayStatus::Reserved,
        _ => {
            return (
                StatusCode::BAD_REQUEST,
                Json(serde_json::json!({"error": "Statut invalide"})),
            );
        }
    };

    // Note: we intentionally keep needs in place when canceling, so the day
    // column stays visible in calendar views with the "Annulé" tag.

    match database::update_opening_day_status(&state.db, day, status).await {
        Ok(true) => {
            let status_label = match status {
                models::OpeningDayStatus::Validated => "Confirmé",
                models::OpeningDayStatus::Canceled => "Annulé",
                models::OpeningDayStatus::Reserved => "Prévu",
            };
            let _ = database::insert_audit(
                &state.db,
                Some(me.id),
                &format!("{} {}", me.first_name, me.last_name),
                "Jour d'ouverture modifié",
                &format!("{day} → {status_label}"),
            )
            .await;
            (
                StatusCode::OK,
                Json(serde_json::json!({"success": true, "status": payload.status})),
            )
        }
        Ok(false) => (
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({"error": "Jour d'ouverture non trouvé"})),
        ),
        Err(e) => {
            error!("Error updating opening day status: {}", e);
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({"error": e.to_string()})),
            )
        }
    }
}

// --- Calendar landing (public: redirect to first pôle, or editor for chiefs) ---

pub async fn calendar_landing(
    jar: SignedCookieJar,
    headers: HeaderMap,
    State(state): State<AppState>,
    Query(query): Query<CalendarViewQuery>,
) -> Response {
    let prefix = get_prefix(&headers);

    // Check if logged-in user is a chief/admin — if so, show the editor
    let staff = if let Some(id) = jar
        .get(crate::auth::SESSION_COOKIE)
        .and_then(|c| c.value().parse::<uuid::Uuid>().ok())
        && let Ok(Some(s)) = database::get_session_staff(&state.db, id).await
    {
        Some(s)
    } else {
        None
    };

    // Fetch pôles
    let poles = match database::get_all_poles(&state.db).await {
        Ok(a) => a,
        Err(e) => {
            error!("Error fetching pôles: {}", e);
            return html! { p { "Error: " (e) } }.into_response();
        }
    };

    // Determine which pôles this user can edit (empty = read-only)
    let editable_ids: Vec<uuid::Uuid> = if let Some(ref s) = staff {
        if s.is_admin || s.is_god {
            poles.iter().map(|a| a.id).collect()
        } else {
            database::get_chief_poles(&state.db, s.id)
                .await
                .unwrap_or_default()
                .iter()
                .map(|a| a.id)
                .collect()
        }
    } else {
        vec![]
    };

    let today = chrono::Local::now().date_naive();
    let from_date = if query.show_past {
        chrono::NaiveDate::from_ymd_opt(2000, 1, 1).unwrap_or(today)
    } else {
        today
    };
    let future_needs = database::get_all_future_needs_with_counts(&state.db, from_date)
        .await
        .unwrap_or_default();

    let registered_staff = if staff.is_some() {
        let need_ids: Vec<_> = future_needs.iter().map(|(need, _, _)| need.id).collect();
        match database::planning::staff_for_needs(&state.db, &need_ids).await {
            Ok(staff) => staff,
            Err(error) => {
                error!("Error fetching registered staff: {error}");
                return (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    html! { p { "Impossible de charger les présences." } },
                )
                    .into_response();
            }
        }
    } else {
        HashMap::new()
    };

    // Collect all days shown in the calendar and fetch opening day status
    let calendar_days: Vec<chrono::NaiveDate> =
        future_needs.iter().map(|(n, _, _)| n.day).collect();
    let opening_days = database::get_opening_days_for_dates(&state.db, &calendar_days)
        .await
        .unwrap_or_default();

    let is_admin = staff.as_ref().is_some_and(|s| s.is_admin || s.is_god);
    let can_manage_operations = if let Some(staff) = &staff {
        match crate::auth::can_manage_operations(&state, staff).await {
            Ok(allowed) => allowed,
            Err(error) => {
                error!(%error, "Cannot check operations permission for the calendar");
                return StatusCode::INTERNAL_SERVER_ERROR.into_response();
            }
        }
    } else {
        false
    };

    templates::calendar_editor(
        &poles,
        &editable_ids,
        &future_needs,
        &registered_staff,
        &prefix,
        &templates::CalendarAccess {
            logged_in: staff.is_some(),
            is_admin,
            can_manage_operations,
        },
        &opening_days,
        query.show_past,
        today,
    )
    .into_response()
}

// --- Calendar editor (needs management) ---

#[derive(Debug, Deserialize)]
pub struct NeedsQuery {
    pole_id: uuid::Uuid,
}

pub async fn api_get_needs(
    RequireChief(_staff): RequireChief,
    State(state): State<AppState>,
    Query(params): Query<NeedsQuery>,
) -> impl IntoResponse {
    match database::get_needs_for_pole(&state.db, params.pole_id).await {
        Ok(needs) => {
            let json_needs: Vec<serde_json::Value> = needs
                .iter()
                .map(|n| {
                    serde_json::json!({
                        "id": n.id,
                        "day": n.day.format("%Y-%m-%d").to_string(),
                        "pole": n.pole,
                        "quantity": n.quantity,
                        "minimal_quantity": n.minimal_quantity,
                        "nightly": n.nightly,
                    })
                })
                .collect();
            (StatusCode::OK, Json(serde_json::json!(json_needs))).into_response()
        }
        Err(e) => {
            error!("Error fetching needs: {}", e);
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({"error": e.to_string()})),
            )
                .into_response()
        }
    }
}

pub async fn api_get_need_days(
    RequireChief(_staff): RequireChief,
    State(state): State<AppState>,
) -> impl IntoResponse {
    match database::get_all_need_days(&state.db).await {
        Ok(days) => {
            let json_days: Vec<String> = days
                .iter()
                .map(|d| d.format("%Y-%m-%d").to_string())
                .collect();
            (StatusCode::OK, Json(serde_json::json!(json_days))).into_response()
        }
        Err(e) => {
            error!("Error fetching need days: {}", e);
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({"error": e.to_string()})),
            )
                .into_response()
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct NeedsByDayQuery {
    day: String,
}

pub async fn api_get_needs_by_day(
    RequireChief(_staff): RequireChief,
    State(state): State<AppState>,
    Query(params): Query<NeedsByDayQuery>,
) -> impl IntoResponse {
    let day = match chrono::NaiveDate::parse_from_str(&params.day, "%Y-%m-%d") {
        Ok(d) => d,
        Err(e) => {
            return (
                StatusCode::BAD_REQUEST,
                Json(serde_json::json!({"error": format!("Invalid date: {}", e)})),
            )
                .into_response();
        }
    };

    match database::get_needs_for_day(&state.db, day).await {
        Ok(needs) => {
            let json_needs: Vec<serde_json::Value> = needs
                .iter()
                .map(|n| {
                    serde_json::json!({
                        "id": n.id,
                        "day": n.day.format("%Y-%m-%d").to_string(),
                        "pole": n.pole,
                        "quantity": n.quantity,
                        "minimal_quantity": n.minimal_quantity,
                        "nightly": n.nightly,
                    })
                })
                .collect();
            (StatusCode::OK, Json(serde_json::json!(json_needs))).into_response()
        }
        Err(e) => {
            error!("Error fetching needs by day: {}", e);
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({"error": e.to_string()})),
            )
                .into_response()
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct UpsertNeedRequest {
    pole_id: uuid::Uuid,
    day: String,
    quantity: i16,
    minimal_quantity: i16,
    #[serde(default)]
    nightly: bool,
}

pub async fn api_upsert_need(
    RequireChief(chief): RequireChief,
    State(state): State<AppState>,
    Json(payload): Json<UpsertNeedRequest>,
) -> impl IntoResponse {
    // Authorization: admins can edit all, chiefs only their pôles
    if !chief.is_admin && !chief.is_god {
        let my_poles = database::get_chief_poles(&state.db, chief.id)
            .await
            .unwrap_or_default();
        if !my_poles.iter().any(|a| a.id == payload.pole_id) {
            return (
                StatusCode::FORBIDDEN,
                Json(serde_json::json!({"error": "Vous n'êtes pas chef de ce pôle"})),
            );
        }
    }

    if let Err(error) =
        models::validate_staffing_thresholds(payload.quantity, payload.minimal_quantity)
    {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": error})),
        );
    }

    let day = match chrono::NaiveDate::parse_from_str(&payload.day, "%Y-%m-%d") {
        Ok(d) => d,
        Err(e) => {
            return (
                StatusCode::BAD_REQUEST,
                Json(serde_json::json!({"error": format!("Invalid date: {}", e)})),
            );
        }
    };

    match database::upsert_need(
        &state.db,
        payload.pole_id,
        day,
        payload.quantity,
        payload.minimal_quantity,
        payload.nightly,
    )
    .await
    {
        Ok(need) => {
            let pole_name = database::get_pole_by_id(&state.db, payload.pole_id)
                .await
                .ok()
                .flatten()
                .map_or_else(String::new, |a| a.name);
            let _ = database::insert_audit(
                &state.db,
                Some(chief.id),
                &format!("{} {}", chief.first_name, chief.last_name),
                "Création/modification besoin",
                &format!(
                    "{} {} comfortable={} minimal={} nightly={}",
                    pole_name,
                    payload.day,
                    payload.quantity,
                    payload.minimal_quantity,
                    payload.nightly
                ),
            )
            .await;
            (
                StatusCode::OK,
                Json(serde_json::json!({
                    "id": need.id,
                    "day": need.day.format("%Y-%m-%d").to_string(),
                    "pole": need.pole,
                    "quantity": need.quantity,
                    "minimal_quantity": need.minimal_quantity,
                    "nightly": need.nightly,
                })),
            )
        }
        Err(e) => {
            error!("Error upserting need: {}", e);
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({"error": e.to_string()})),
            )
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct DeleteNeedRequest {
    pole_id: uuid::Uuid,
    day: String,
}

pub async fn api_delete_need(
    RequireChief(chief): RequireChief,
    State(state): State<AppState>,
    Json(payload): Json<DeleteNeedRequest>,
) -> impl IntoResponse {
    // Authorization: admins can edit all, chiefs only their pôles
    if !chief.is_admin && !chief.is_god {
        let my_poles = database::get_chief_poles(&state.db, chief.id)
            .await
            .unwrap_or_default();
        if !my_poles.iter().any(|a| a.id == payload.pole_id) {
            return (
                StatusCode::FORBIDDEN,
                Json(serde_json::json!({"error": "Vous n'êtes pas chef de ce pôle"})),
            );
        }
    }

    let day = match chrono::NaiveDate::parse_from_str(&payload.day, "%Y-%m-%d") {
        Ok(d) => d,
        Err(e) => {
            return (
                StatusCode::BAD_REQUEST,
                Json(serde_json::json!({"error": format!("Invalid date: {}", e)})),
            );
        }
    };

    match database::delete_need(&state.db, payload.pole_id, day).await {
        Ok(deleted) => {
            if deleted {
                let pole_name = database::get_pole_by_id(&state.db, payload.pole_id)
                    .await
                    .ok()
                    .flatten()
                    .map_or_else(String::new, |a| a.name);
                let _ = database::insert_audit(
                    &state.db,
                    Some(chief.id),
                    &format!("{} {}", chief.first_name, chief.last_name),
                    "Suppression besoin",
                    &format!("{} {}", pole_name, payload.day),
                )
                .await;
            }
            (
                StatusCode::OK,
                Json(serde_json::json!({"deleted": deleted})),
            )
        }
        Err(e) => {
            error!("Error deleting need: {}", e);
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({"error": e.to_string()})),
            )
        }
    }
}
