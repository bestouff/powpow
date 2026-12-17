//! One-time newsletters use the same frozen, durable deliveries as hook resends.
use anyhow::{Result, ensure};
use uuid::Uuid;

use crate::{
    AppState, database, email_recipients,
    mails::{self, Template, Values, resend::Message},
    models::Staff,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, sqlx::Type)]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub enum Audience {
    Everyone,
    Members,
    CurrentMembers,
    PlannedMembers,
}

impl Audience {
    pub const ALL: [Self; 4] = [
        Self::Everyone,
        Self::Members,
        Self::CurrentMembers,
        Self::PlannedMembers,
    ];

    pub fn action(self) -> &'static str {
        match self {
            Self::Everyone => "send_everyone",
            Self::Members => "send_members",
            Self::CurrentMembers => "send_current_members",
            Self::PlannedMembers => "send_planned_members",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Everyone => "Toutes les personnes connues",
            Self::Members => "Adhérents actuels et anciens",
            Self::CurrentMembers => "Adhérents à jour",
            Self::PlannedMembers => "Adhérents à jour au planning de la saison actuelle",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Everyone => {
                "Tous les contacts de la base : fiches bénévoles, payeurs et bénéficiaires HelloAsso, espèces/chèques et forfaits, même sans fiche bénévole."
            }
            Self::Members => {
                "Toutes les personnes ayant une adhésion enregistrée, quelle que soit la saison, y compris les adhésions payées encore à importer."
            }
            Self::CurrentMembers => {
                "Les personnes ayant une adhésion pour la saison actuelle ou une saison future, y compris les adhésions payées encore à importer."
            }
            Self::PlannedMembers => {
                "Les adhérents à jour ayant au moins une présence au planning de la saison actuelle (du 1er juin au 31 mai), passée ou à venir, sur leur fiche bénévole."
            }
        }
    }
}

pub async fn save_and_queue(
    state: &AppState,
    template: &Template,
    staff: &Staff,
    id: Uuid,
    audience: Audience,
) -> Result<()> {
    ensure!(
        template.hook == "newsletter",
        "Cet envoi est réservé à la newsletter."
    );
    let contacts = database::mails::newsletter::contacts(&state.db, audience).await?;
    let skipped = i32::try_from(
        contacts
            .iter()
            .filter(|person| !crate::auto_import::valid_email(person.email.trim()))
            .count(),
    )?;
    // Group only the selected audience, so an unrelated household member is not
    // named in a message addressed to current or participating members.
    let recipients = email_recipients::group_recipients(
        contacts
            .iter()
            .filter(|person| crate::auto_import::valid_email(person.email.trim()))
            .map(|person| {
                (
                    person.email.as_str(),
                    person.first_name.as_str(),
                    person.last_name.as_str(),
                )
            }),
    );
    let common = Values::new(state, "");
    let messages = recipients
        .into_iter()
        .map(|person| {
            Ok(Message {
                key: person.email.clone(),
                name: person.name(),
                rendered: mails::render(
                    template,
                    &common
                        .clone()
                        .recipient(&person.first_name, &person.last_name),
                    &state.config.public_base_url,
                )?,
                address: person.email,
                membership_staff: None,
            })
        })
        .collect::<Result<Vec<_>>>()?;
    database::mails::resends::save_and_queue(
        &state.db,
        template,
        staff,
        id,
        &messages,
        skipped,
        Some(audience),
    )
    .await
}
