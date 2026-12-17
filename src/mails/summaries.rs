use crate::{AppState, auto_import::Source, database, mails::Values, templates};
use anyhow::Result;

pub fn reviews(state: &AppState, reviews: &[(Source, String)]) -> Values {
    let body = maud::html! {
        ul { @for (source, reason) in reviews {
            li { a href=(state.config.public_base_url.join(source.import_path().trim_start_matches('/')).expect("import path")) { (source.label()) } " — " (reason) }
        } }
    }.into_string();
    Values::new(state, "")
        .with("count", reviews.len().to_string())
        .with("reviews", body)
}

/// Automatic and explicitly requested recaps use the same content and opt-outs.
pub async fn weekly(state: &AppState) -> Result<Option<(Vec<String>, Values)>> {
    let unimported =
        database::list_unimported_names(&state.db, crate::get_current_season()).await?;
    let today = chrono::Local::now().date_naive();
    let upcoming =
        database::get_upcoming_needs_deficit(&state.db, today, today + chrono::Duration::days(7))
            .await?;
    if unimported.is_empty() && upcoming.is_empty() {
        return Ok(None);
    }
    let addresses = database::get_admin_emails_for_weekly(&state.db).await?;
    let pending = maud::html! {
        ul { @for (first, last, source) in &unimported {
            li { (first) " " (last) " " em { "(" (source) ")" } }
        } }
    }
    .into_string();
    Ok(Some((
        addresses,
        Values::new(state, "")
            .with("pending_imports", pending)
            .with(
                "upcoming_needs",
                templates::render_upcoming_week_email(&upcoming),
            ),
    )))
}
