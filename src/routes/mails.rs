use crate::{
    AppState,
    auth::RequireAdmin,
    database, get_prefix,
    mails::{self, Template},
    templates,
};
use axum::{
    Json,
    extract::{Form, Path, Query, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Redirect, Response},
};

pub async fn list(RequireAdmin(_): RequireAdmin, headers: HeaderMap) -> Response {
    templates::mails::list(&get_prefix(&headers)).into_response()
}

pub async fn edit(
    RequireAdmin(_): RequireAdmin,
    headers: HeaderMap,
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(query): Query<EditQuery>,
) -> Response {
    if mails::hook(&id).is_none() {
        return StatusCode::NOT_FOUND.into_response();
    }
    match database::mails::get(&state.db, &id).await {
        Ok(template) => {
            let batch = if let Some(resend) = query.resend {
                match database::mails::resends::status(&state.db, &id, resend).await {
                    Ok(Some(status)) => Some(status),
                    Ok(None) => return StatusCode::NOT_FOUND.into_response(),
                    Err(error) => {
                        tracing::error!("Cannot load email resend: {error}");
                        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
                    }
                }
            } else {
                None
            };
            templates::mails::edit(
                &get_prefix(&headers),
                &template,
                None,
                uuid::Uuid::new_v4(),
                batch.as_ref(),
                query.saved,
            )
            .into_response()
        }
        Err(error) => {
            tracing::error!("Cannot load email template: {error}");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

#[derive(serde::Deserialize)]
pub struct EditQuery {
    resend: Option<uuid::Uuid>,
    #[serde(default)]
    saved: bool,
}

#[derive(serde::Deserialize)]
pub struct Draft {
    subject: String,
    body: String,
}

#[derive(Default, serde::Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    #[default]
    Save,
    SaveAndResend,
    SendEveryone,
    SendMembers,
    SendCurrentMembers,
    SendPlannedMembers,
}

impl Action {
    fn audience(&self) -> Option<mails::newsletter::Audience> {
        use mails::newsletter::Audience;
        match self {
            Self::SendEveryone => Some(Audience::Everyone),
            Self::SendMembers => Some(Audience::Members),
            Self::SendCurrentMembers => Some(Audience::CurrentMembers),
            Self::SendPlannedMembers => Some(Audience::PlannedMembers),
            Self::Save | Self::SaveAndResend => None,
        }
    }

    fn available_for(&self, hook: &str) -> bool {
        match self {
            Self::Save => true,
            Self::SaveAndResend => mails::resend::scope(hook).is_some(),
            _ => hook == "newsletter",
        }
    }
}

#[derive(serde::Deserialize)]
pub struct SaveForm {
    #[serde(flatten)]
    draft: Draft,
    #[serde(default)]
    action: Action,
    resend_id: Option<uuid::Uuid>,
}

pub async fn save(
    RequireAdmin(staff): RequireAdmin,
    headers: HeaderMap,
    State(state): State<AppState>,
    Path(id): Path<String>,
    Form(form): Form<SaveForm>,
) -> Response {
    if mails::hook(&id).is_none() {
        return StatusCode::NOT_FOUND.into_response();
    }
    let prefix = get_prefix(&headers);
    let resend_id = form.resend_id.unwrap_or_else(uuid::Uuid::new_v4);
    let template = Template {
        hook: id,
        subject: form.draft.subject,
        body: form.draft.body,
    };
    if !form.action.available_for(&template.hook)
        || (form.action != Action::Save && form.resend_id.is_none())
    {
        return (
            StatusCode::BAD_REQUEST,
            templates::mails::edit(
                &prefix,
                &template,
                Some("Envoi indisponible pour ce formulaire. Rechargez la page."),
                resend_id,
                None,
                false,
            ),
        )
            .into_response();
    }
    if let Err(error) = mails::render(
        &template,
        &mails::sample(&state),
        &state.config.public_base_url,
    ) {
        return (
            StatusCode::BAD_REQUEST,
            templates::mails::edit(
                &prefix,
                &template,
                Some(&error.to_string()),
                resend_id,
                None,
                false,
            ),
        )
            .into_response();
    }
    let result = if let Some(audience) = form.action.audience() {
        mails::newsletter::save_and_queue(&state, &template, &staff, resend_id, audience).await
    } else if form.action == Action::SaveAndResend {
        mails::resend::save_and_queue(&state, &template, &staff, resend_id).await
    } else {
        database::mails::save(&state.db, &template, &staff).await
    };
    match result {
        Ok(()) => {
            let location = if form.action != Action::Save {
                format!("{prefix}/mails/{}?resend={resend_id}", template.hook)
            } else if template.hook == "newsletter" {
                format!("{prefix}/mails/newsletter?saved=true")
            } else {
                format!("{prefix}/mails")
            };
            Redirect::to(&location).into_response()
        }
        Err(error) => {
            tracing::error!("Cannot save email template: {error}");
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                templates::mails::edit(
                    &prefix,
                    &template,
                    Some("Enregistrement impossible. Réessayez."),
                    resend_id,
                    None,
                    false,
                ),
            )
                .into_response()
        }
    }
}

pub async fn preview(
    RequireAdmin(_): RequireAdmin,
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(draft): Json<Draft>,
) -> Response {
    if mails::hook(&id).is_none() {
        return StatusCode::NOT_FOUND.into_response();
    }
    let template = Template {
        hook: id,
        subject: draft.subject,
        body: draft.body,
    };
    match mails::render(
        &template,
        &mails::sample(&state),
        &state.config.public_base_url,
    ) {
        Ok(mail) => Json(mail).into_response(),
        Err(error) => (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": error.to_string()})),
        )
            .into_response(),
    }
}
