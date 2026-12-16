use axum::{
    extract::State,
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use chrono::Local;
use maud::html;

use crate::{AppState, auth::RequireStaff, database, get_prefix, templates};

pub async fn page(
    RequireStaff(staff): RequireStaff,
    headers: HeaderMap,
    State(state): State<AppState>,
) -> Response {
    let today = Local::now().date_naive();
    let tomorrow = today.succ_opt().expect("current date has a next day");
    let dates = [today];
    let season = crate::get_current_season();
    match tokio::try_join!(
        database::planning::for_day(&state.db, today),
        database::get_opening_days_for_dates(&state.db, &dates),
        database::get_all_equipments(&state.db),
        database::planning::has_activity(&state.db, tomorrow),
        crate::auth::can_manage_operations(&state, &staff),
        database::season_passes::for_season(&state.db, season),
        crate::auth::can_handle_cash(&state, &staff),
    ) {
        Ok((
            planning,
            opening_days,
            equipments,
            tomorrow_has_activity,
            can_manage_operations,
            season_passes,
            can_handle_cash,
        )) => (
            [(header::CACHE_CONTROL, "private, no-store")],
            templates::today_page(
                &get_prefix(&headers),
                &templates::TodayPage {
                    today,
                    planning: &planning,
                    opening_status: opening_days.first().map(|day| day.status),
                    equipments: &equipments,
                    forecast: state.forecast.for_date(today).as_ref(),
                    tomorrow_pdf: tomorrow_has_activity.then_some(tomorrow),
                    can_manage_operations,
                    season_passes: &season_passes,
                    season,
                    can_handle_cash,
                    can_review_passes: staff.is_admin || staff.is_god,
                },
            ),
        )
            .into_response(),
        Err(error) => {
            tracing::error!(%error, "Cannot load today's information");
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                html! { p { "Impossible de charger les informations du jour." } },
            )
                .into_response()
        }
    }
}
