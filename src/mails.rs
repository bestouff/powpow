//! Database-backed hook templates. Values are substituted after Markdown parsing
//! so names and visitor messages never become Markdown or executable HTML.

use anyhow::{Result, anyhow, ensure};
use std::collections::BTreeMap;

use crate::{AppState, database, models::Staff};

pub mod membership;
pub mod newsletter;
pub mod resend;
pub mod summaries;

pub struct Hook {
    pub id: &'static str,
    pub label: &'static str,
    pub description: &'static str,
    pub variables: &'static [(&'static str, &'static str)],
    pub blocks: &'static [&'static str],
    pub required: &'static [&'static str],
}

const POLE: &[(&str, &str)] = &[("pole", "Nom du pôle")];
pub const COMMON: &[(&str, &str)] = &[
    ("entity", "Nom de l’association"),
    ("version", "Version de PowPow"),
    ("site_url", "Adresse publique de PowPow"),
    ("name", "Nom du destinataire"),
    ("first_name", "Prénom du destinataire, si connu"),
    ("last_name", "Nom de famille du destinataire, si connu"),
];

pub const HOOKS: &[Hook] = &[
    Hook {
        id: "newsletter",
        label: "Newsletter générique",
        description: "Un email ponctuel : rédigez votre message, puis choisissez à qui l’envoyer une seule fois.",
        variables: &[],
        blocks: &[],
        required: &[],
    },
    Hook {
        id: "login",
        label: "Connexion",
        description: "Lien de connexion personnel, valable 24 heures.",
        variables: &[("login_url", "Lien de connexion (obligatoire)")],
        blocks: &[],
        required: &["login_url"],
    },
    Hook {
        id: "email_change",
        label: "Changement d’adresse email",
        description: "Confirmation envoyée à la nouvelle adresse.",
        variables: &[
            ("confirmation_url", "Lien de confirmation (obligatoire)"),
            ("new_email", "Nouvelle adresse email"),
        ],
        blocks: &[],
        required: &["confirmation_url"],
    },
    Hook {
        id: "contact",
        label: "Formulaire de contact",
        description: "Message envoyé à l’association ; répondre contacte le visiteur.",
        variables: &[
            ("sender_name", "Nom du visiteur"),
            ("sender_email", "Email du visiteur"),
            ("contact_subject", "Objet du visiteur"),
            ("message", "Message du visiteur (bloc)"),
        ],
        blocks: &["message"],
        required: &["message"],
    },
    Hook {
        id: "admin_granted",
        label: "Droits administrateur accordés",
        description: "Notification au bénévole concerné.",
        variables: &[],
        blocks: &[],
        required: &[],
    },
    Hook {
        id: "admin_removed",
        label: "Droits administrateur retirés",
        description: "Notification au bénévole concerné.",
        variables: &[],
        blocks: &[],
        required: &[],
    },
    Hook {
        id: "god_granted",
        label: "Droits God accordés",
        description: "Notification au bénévole concerné.",
        variables: &[],
        blocks: &[],
        required: &[],
    },
    Hook {
        id: "god_removed",
        label: "Droits God retirés",
        description: "Notification au bénévole concerné.",
        variables: &[],
        blocks: &[],
        required: &[],
    },
    Hook {
        id: "pole_request",
        label: "Demande d’inscription à un pôle",
        description: "Demande envoyée aux chefs du pôle.",
        variables: &[
            ("pole", "Nom du pôle"),
            ("staff_name", "Nom du bénévole demandeur"),
        ],
        blocks: &[],
        required: &[],
    },
    Hook {
        id: "pole_validated",
        label: "Inscription à un pôle validée",
        description: "Confirmation au bénévole.",
        variables: POLE,
        blocks: &[],
        required: &[],
    },
    Hook {
        id: "chief_granted",
        label: "Nomination d’un chef",
        description: "Notification au nouveau chef de pôle.",
        variables: POLE,
        blocks: &[],
        required: &[],
    },
    Hook {
        id: "chief_removed",
        label: "Retrait du rôle de chef",
        description: "Notification à l’ancien chef de pôle.",
        variables: POLE,
        blocks: &[],
        required: &[],
    },
    Hook {
        id: "import_review",
        label: "Adhésions à vérifier",
        description: "Nouveaux cas ambigus, selon les préférences email des administrateurs.",
        variables: &[
            ("count", "Nombre d’adhésions"),
            ("reviews", "Liste des adhésions à vérifier (bloc)"),
        ],
        blocks: &["reviews"],
        required: &["reviews"],
    },
    Hook {
        id: "weekly_digest",
        label: "Récapitulatif du lundi",
        description: "Adhésions en attente et besoins de la semaine, selon les préférences des administrateurs.",
        variables: &[
            ("pending_imports", "Adhésions à importer (bloc)"),
            ("upcoming_needs", "Besoins de la semaine (bloc)"),
        ],
        blocks: &["pending_imports", "upcoming_needs"],
        required: &["pending_imports", "upcoming_needs"],
    },
    Hook {
        id: "membership_paid",
        label: "Adhésion payée",
        description: "Après rattachement d’un nouveau paiement HelloAsso, espèces ou chèque à une fiche. Les paiements historiques antérieurs à l’activation sont exclus.",
        variables: &[
            ("amount", "Montant en euros"),
            ("payment_method", "Moyen de paiement"),
            ("payment_date", "Date du paiement"),
            ("season", "Saison d’adhésion"),
            ("profile_url", "Lien vers la fiche du bénévole"),
        ],
        blocks: &[],
        required: &[],
    },
];

pub fn hook(id: &str) -> Option<&'static Hook> {
    HOOKS.iter().find(|hook| hook.id == id)
}

#[derive(Clone, sqlx::FromRow)]
pub struct Template {
    pub hook: String,
    pub subject: String,
    pub body: String,
}

#[derive(Clone)]
pub struct Values(BTreeMap<String, String>);

impl Values {
    pub fn new(state: &AppState, name: &str) -> Self {
        Self(BTreeMap::new())
            .with("entity", &state.config.entity_name)
            .with("version", env!("CARGO_PKG_VERSION"))
            .with("site_url", state.config.public_base_url.as_str())
            .with("name", name)
            .with("first_name", "")
            .with("last_name", "")
    }

    pub fn recipient(self, first_name: &str, last_name: &str) -> Self {
        self.with("name", format!("{first_name} {last_name}").trim())
            .with("first_name", first_name)
            .with("last_name", last_name)
    }

    pub fn with(mut self, key: &str, value: impl Into<String>) -> Self {
        self.0.insert(key.to_string(), value.into());
        self
    }
}

fn substitute(source: &str, mut value: impl FnMut(&str) -> Result<String>) -> Result<String> {
    let mut result = String::new();
    let mut rest = source;
    while let Some((before, after)) = rest.split_once("{{") {
        ensure!(!before.contains("}}"), "Variable mal formée.");
        result.push_str(before);
        let (key, after) = after
            .split_once("}}")
            .ok_or_else(|| anyhow!("Variable non fermée."))?;
        result.push_str(&value(key.trim())?);
        rest = after;
    }
    ensure!(!rest.contains("}}"), "Variable mal formée.");
    result.push_str(rest);
    Ok(result)
}

pub fn validate(template: &Template) -> Result<()> {
    let hook = hook(&template.hook).ok_or_else(|| anyhow!("Modèle inconnu."))?;
    ensure!(
        !template.subject.trim().is_empty()
            && template.subject.chars().count() <= 500
            && !template.subject.contains(['\r', '\n']),
        "L’objet doit contenir entre 1 et 500 caractères sur une ligne."
    );
    ensure!(
        !template.body.trim().is_empty() && template.body.len() <= 100_000,
        "Le contenu doit contenir entre 1 et 100 000 octets."
    );
    let mut body_keys = Vec::new();
    for (is_subject, source) in [(true, &template.subject), (false, &template.body)] {
        substitute(source, |key| {
            ensure!(
                COMMON
                    .iter()
                    .chain(hook.variables)
                    .any(|(name, _)| *name == key),
                "Variable inconnue : {{{{{key}}}}}."
            );
            ensure!(
                !is_subject || !hook.blocks.contains(&key),
                "Le bloc {{{{{key}}}}} est réservé au contenu."
            );
            if !is_subject {
                body_keys.push(key.to_string());
            }
            Ok(String::new())
        })?;
    }
    for key in hook.required {
        ensure!(
            body_keys.iter().any(|name| name == key),
            "Le contenu doit inclure {{{{{key}}}}}."
        );
    }
    Ok(())
}

#[derive(serde::Serialize)]
pub struct Rendered {
    pub subject: String,
    pub html: String,
}

pub fn render(template: &Template, values: &Values, base: &reqwest::Url) -> Result<Rendered> {
    use pulldown_cmark::{Event, Options, Parser, Tag};
    validate(template)?;
    let hook = hook(&template.hook).expect("validated hook");
    let get = |key: &str| {
        values
            .0
            .get(key)
            .cloned()
            .ok_or_else(|| anyhow!("Valeur manquante : {key}"))
    };
    let subject = substitute(&template.subject, get)?;
    ensure!(
        !subject.contains(['\r', '\n']) && subject.len() <= 998,
        "Objet rendu invalide."
    );
    // Opaque markers protect placeholder names from Markdown parsing. Replacement
    // values cannot contain these per-render random markers or become new variables.
    let marker = uuid::Uuid::new_v4().simple().to_string();
    let mut replacements = Vec::new();
    let source = substitute(&template.body, |key| {
        let token = format!("PP{marker}V{}END", replacements.len());
        replacements.push((token.clone(), get(key)?, hook.blocks.contains(&key)));
        Ok(token)
    })?;
    let absolute = |dest: pulldown_cmark::CowStr<'_>| -> pulldown_cmark::CowStr<'static> {
        if dest.starts_with('/') && !dest.starts_with("//") {
            base.join(dest.trim_start_matches('/'))
                .map_or_else(|_| dest.to_string(), |url| url.to_string())
                .into()
        } else {
            dest.to_string().into()
        }
    };
    let parser = Parser::new_ext(&source, Options::all()).map(|event| match event {
        Event::Start(Tag::Image {
            link_type,
            dest_url,
            title,
            id,
        }) => Event::Start(Tag::Image {
            link_type,
            dest_url: absolute(dest_url),
            title,
            id,
        }),
        Event::Start(Tag::Link {
            link_type,
            dest_url,
            title,
            id,
        }) => Event::Start(Tag::Link {
            link_type,
            dest_url: absolute(dest_url),
            title,
            id,
        }),
        other => other,
    });
    let mut html = String::new();
    pulldown_cmark::html::push_html(&mut html, parser);
    for (token, value, block) in replacements {
        if block {
            let paragraph = format!("<p>{token}</p>");
            html = html.replace(&paragraph, &value);
            ensure!(
                !html.contains(&token),
                "Chaque bloc doit être seul dans un paragraphe, entouré de lignes vides."
            );
        } else {
            html = html.replace(&token, &crate::templates::escape_html_public(&value));
        }
    }
    let html = ammonia::Builder::default()
        .url_relative(ammonia::UrlRelative::RewriteWithBase(base.clone()))
        .clean(&html)
        .to_string();
    Ok(Rendered { subject, html })
}

pub fn sample(state: &AppState) -> Values {
    Values::new(state, "Camille Martin")
        .recipient("Camille", "Martin")
        .with(
            "login_url",
            state
                .config
                .public_base_url
                .join("login?example=1")
                .unwrap()
                .to_string(),
        )
        .with(
            "confirmation_url",
            state
                .config
                .public_base_url
                .join("email-change?example=1")
                .unwrap()
                .to_string(),
        )
        .with("sender_name", "Alex Dupont")
        .with("new_email", "camille@example.org")
        .with("sender_email", "alex@example.org")
        .with("contact_subject", "Une question sur le bénévolat")
        .with("message", "<p>Bonjour,<br>Comment rejoindre l’équipe ?</p>")
        .with("staff_name", "Alex Dupont")
        .with("pole", "Accueil")
        .with("count", "1")
        .with(
            "reviews",
            "<ul><li>Adhésion exemple — identité à vérifier</li></ul>",
        )
        .with(
            "pending_imports",
            "<ul><li>Alex Dupont (HelloAsso)</li></ul>",
        )
        .with(
            "upcoming_needs",
            "<ul><li>Samedi — Accueil : 2 bénévoles manquants</li></ul>",
        )
        .with("amount", "20,00 €")
        .with("payment_method", "chèque")
        .with(
            "payment_date",
            chrono::Local::now().format("%d/%m/%Y").to_string(),
        )
        .with("season", crate::get_current_season().to_string())
        .with(
            "profile_url",
            state
                .config
                .public_base_url
                .join("login")
                .unwrap()
                .to_string(),
        )
}

pub async fn send(
    state: &AppState,
    id: &str,
    address: &str,
    name: &str,
    values: &Values,
) -> Result<()> {
    let template = database::mails::get(&state.db, id).await?;
    let mail = render(&template, values, &state.config.public_base_url)?;
    crate::personal_email::send(state, address, name, &mail.subject, mail.html).await
}

pub async fn notify_person(state: &AppState, id: &str, person: &Staff, values: &Values) {
    let name = format!("{} {}", person.first_name, person.last_name);
    if let Err(error) = send(
        state,
        id,
        &person.email,
        &name,
        &values
            .clone()
            .recipient(&person.first_name, &person.last_name),
    )
    .await
    {
        tracing::warn!("Email {id} failed: {error}");
    }
}

pub async fn notify(state: &AppState, id: &str, addresses: &[String], values: &Values) {
    let recipients = match database::get_notification_recipients(&state.db, addresses).await {
        Ok(recipients) => recipients,
        Err(error) => {
            tracing::warn!("Cannot resolve email recipients: {error}");
            crate::email_recipients::group_recipients(
                addresses.iter().map(|email| (email.as_str(), "", "")),
            )
        }
    };
    for recipient in recipients {
        let name = recipient.name();
        if let Err(error) = send(
            state,
            id,
            &recipient.email,
            &name,
            &values
                .clone()
                .recipient(&recipient.first_name, &recipient.last_name),
        )
        .await
        {
            tracing::warn!("Email {id} failed: {error}");
        }
    }
}
