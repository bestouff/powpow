//! Recipient selection and durable, explicit re-sends of saved hook templates.
use crate::{
    AppState, database,
    mails::{self, Rendered, Template, Values},
    models::Staff,
};
use anyhow::{Result, ensure};
use database::mails::resends::{self, Person};
use uuid::Uuid;

pub fn scope(hook: &str) -> Option<String> {
    Some(match hook {
        "membership_paid" => format!("Tous les adhérents ayant un paiement confirmé pour la saison {} (y compris les paiements antérieurs à l’activation des emails). Un email par personne, avec son dernier paiement de la saison.", crate::get_current_season()),
        "admin_granted" => "Tous les administrateurs actuels.".into(),
        "god_granted" => "Toutes les personnes ayant actuellement les droits God.".into(),
        "pole_validated" => "Tous les bénévoles ayant un rôle validé, un email par personne et par pôle.".into(),
        "chief_granted" => "Tous les chefs actuels, un email par personne et par pôle.".into(),
        "pole_request" => "Les chefs de chaque pôle ayant des demandes de validation en attente, un email par demande.".into(),
        "import_review" => "Les administrateurs abonnés aux alertes d’import, avec les adhésions encore à vérifier.".into(),
        "weekly_digest" => "Les administrateurs abonnés au récapitulatif, avec les adhésions en attente et les besoins des sept prochains jours.".into(),
        _ => return None,
    })
}

struct Target {
    key: String,
    address: String,
    name: String,
    values: Values,
    membership_staff: Option<(Uuid, i16)>,
}

impl Target {
    fn person(person: &Person, key: String, values: Values) -> Self {
        Self {
            key,
            address: person.email.trim().to_string(),
            name: format!("{} {}", person.first_name, person.last_name),
            values: values.recipient(&person.first_name, &person.last_name),
            membership_staff: None,
        }
    }
}

pub struct Message {
    pub key: String,
    pub address: String,
    pub name: String,
    pub rendered: Rendered,
    pub membership_staff: Option<(Uuid, i16)>,
}

async fn grouped(
    state: &AppState,
    addresses: &[String],
    key: &str,
    values: &Values,
) -> Result<Vec<Target>> {
    Ok(database::get_notification_recipients(&state.db, addresses)
        .await?
        .into_iter()
        .map(|person| Target {
            key: format!("{key}:{}", person.email),
            name: person.name(),
            values: values
                .clone()
                .recipient(&person.first_name, &person.last_name),
            address: person.email,
            membership_staff: None,
        })
        .collect())
}

async fn targets(state: &AppState, hook: &str) -> Result<Vec<Target>> {
    let common = Values::new(state, "");
    let mut targets = Vec::new();
    match hook {
        "membership_paid" => {
            for member in resends::paid_members(&state.db, crate::get_current_season()).await? {
                let values = common
                    .clone()
                    .with(
                        "amount",
                        format!("{},{:02} €", member.cents / 100, member.cents % 100),
                    )
                    .with("payment_method", member.method)
                    .with(
                        "payment_date",
                        member.date.map_or_else(
                            || "date inconnue".into(),
                            |date| date.format("%d/%m/%Y").to_string(),
                        ),
                    )
                    .with("season", member.season.to_string())
                    .with(
                        "profile_url",
                        state
                            .config
                            .public_base_url
                            .join(&format!("person/{}", member.person.id))?
                            .to_string(),
                    );
                let mut target =
                    Target::person(&member.person, member.person.id.to_string(), values);
                target.membership_staff = Some((member.person.id, member.season));
                targets.push(target);
            }
        }
        "admin_granted" | "god_granted" => {
            for person in resends::privileged(&state.db, hook == "god_granted").await? {
                targets.push(Target::person(
                    &person,
                    person.id.to_string(),
                    common.clone(),
                ));
            }
        }
        "pole_validated" | "chief_granted" | "pole_request" => {
            for role in resends::roles(&state.db, hook).await? {
                let key = format!("{}:{}", role.person.id, role.pole);
                let values = common.clone().with("pole", role.pole_name).with(
                    "staff_name",
                    format!("{} {}", role.person.first_name, role.person.last_name),
                );
                if hook == "pole_request" {
                    let chiefs = database::get_chiefs_for_pole(&state.db, role.pole).await?;
                    let emails = chiefs
                        .into_iter()
                        .map(|chief| chief.email)
                        .collect::<Vec<_>>();
                    targets.extend(grouped(state, &emails, &key, &values).await?);
                } else {
                    targets.push(Target::person(&role.person, key, values));
                }
            }
        }
        "import_review" => {
            let reviews = resends::reviews(&state.db).await?;
            if !reviews.is_empty() {
                let addresses = database::get_admin_emails_for_import(&state.db).await?;
                targets = grouped(
                    state,
                    &addresses,
                    hook,
                    &mails::summaries::reviews(state, &reviews),
                )
                .await?;
            }
        }
        "weekly_digest" => {
            if let Some((addresses, values)) = mails::summaries::weekly(state).await? {
                targets = grouped(state, &addresses, hook, &values).await?;
            }
        }
        _ => anyhow::bail!("Ce modèle ne peut pas être réenvoyé en groupe."),
    }
    Ok(targets)
}

pub async fn save_and_queue(
    state: &AppState,
    template: &Template,
    staff: &Staff,
    id: Uuid,
) -> Result<()> {
    ensure!(
        scope(&template.hook).is_some(),
        "Ce modèle ne peut pas être réenvoyé en groupe."
    );
    let mut messages = Vec::new();
    let mut skipped = 0;
    for target in targets(state, &template.hook).await? {
        if !crate::auto_import::valid_email(&target.address) {
            skipped += 1;
            continue;
        }
        messages.push(Message {
            rendered: mails::render(template, &target.values, &state.config.public_base_url)?,
            key: target.key,
            address: target.address,
            name: target.name,
            membership_staff: target.membership_staff,
        });
    }
    resends::save_and_queue(&state.db, template, staff, id, &messages, skipped, None).await
}

pub async fn deliver_one(state: &AppState) -> Result<bool> {
    let mut tx = state.db.begin().await?;
    let Some(delivery) = resends::next(&mut tx).await? else {
        return Ok(false);
    };
    let result = crate::personal_email::send(
        state,
        &delivery.address,
        &delivery.name,
        &delivery.subject,
        delivery.body,
    )
    .await;
    if let Err(error) = &result {
        tracing::warn!(id = %delivery.id, "Email resend failed: {error}");
    }
    resends::finish(&mut tx, delivery.id, result.is_ok()).await?;
    tx.commit().await?;
    Ok(true)
}

pub async fn run(state: AppState) {
    loop {
        for _ in 0..100 {
            match deliver_one(&state).await {
                Ok(true) => {}
                Ok(false) => break,
                Err(error) => {
                    tracing::error!("Email resend worker: {error}");
                    break;
                }
            }
        }
        tokio::time::sleep(std::time::Duration::from_secs(30)).await;
    }
}
