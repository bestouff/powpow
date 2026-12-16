use maud::{Markup, html};
use uuid::Uuid;

use super::{NavKind, page};
use crate::season_passes::{RecipientCandidate, RecipientReview};

pub(super) fn purchase_date(date: Option<chrono::DateTime<chrono::Utc>>) -> Markup {
    html! {
        @if let Some(date) = date {
            time datetime=(date.to_rfc3339()) {
                (date.with_timezone(&chrono::Local).format("%d/%m/%Y %H:%M"))
            }
        } @else {
            "—"
        }
    }
}

pub fn season_pass_review(
    prefix: &str,
    pass: &RecipientReview,
    candidates: &[RecipientCandidate],
    query: &str,
) -> Markup {
    let endpoint = format!("{prefix}/season-passes/{}/recipient", pass.id);
    let content = html! {
        section .section { div .container {
            h1 .title { "Rapprocher un forfait" }
            a .button.is-light.mb-4 href={(prefix) "/today#season-pass-recipients"} { "Retour aux forfaits" }
            div .box {
                h2 .title.is-5 { (pass.recipient_first_name) " " (pass.recipient_last_name) }
                p { "Email bénéficiaire : " (pass.recipient_email) }
                p { "Payeur : " (pass.payer_first_name) " " (pass.payer_last_name) " — " (pass.payer_email) }
                p { "Saison " (pass.season) " · " (pass.tariff) " · " (if pass.printed { "Imprimé" } else { "Non imprimé" }) }
                p { "Date d'achat : " (purchase_date(pass.purchased_at)) }
                p .help { "Article HelloAsso " (pass.helloasso_item_id)
                    @if let Some(order) = pass.helloasso_order_id { " · commande " (order) }
                }
                @if let Some(reason) = &pass.review_reason { p .mt-3 { (reason) } }
                @if let Some(userid) = pass.userid {
                    p .mt-3 { a href={(prefix) "/person/" (userid)} { "Voir la personne actuellement liée" } }
                }
            }
            form method="get" action=(&endpoint) .mb-5 {
                label .label for="pass-recipient-search" { "Rechercher une personne" }
                div .field.has-addons {
                    div .control.is-expanded {
                        input #pass-recipient-search .input type="search" name="q" value=(query)
                            placeholder="Prénom, nom, email ou téléphone" maxlength="200";
                    }
                    div .control { button .button.is-link type="submit" { "Rechercher" } }
                    div .control { a .button href=(&endpoint) { "Suggestions" } }
                }
            }
            @if candidates.is_empty() { p .mb-4 { "Aucune personne trouvée." } }
            @for candidate in candidates {
                (recipient_candidate(prefix, pass, candidate, &endpoint))
            }
            details .box {
                summary .has-text-weight-semibold { "Créer une nouvelle personne" }
                form method="post" action=(&endpoint) .mt-4 {
                    input type="hidden" name="action" value="create";
                    input type="hidden" name="expected_version" value=(pass.recipient_version);
                    @for (name, label, value, kind, required, max) in [
                        ("first_name", "Prénom", &pass.recipient_first_name, "text", true, 200),
                        ("last_name", "Nom", &pass.recipient_last_name, "text", true, 200),
                        ("email", "Email bénéficiaire (facultatif)", &pass.recipient_email, "email", false, 320),
                    ] {
                        div .field {
                            label .label for={"pass-recipient-" (name)} { (label) }
                            input .input id={"pass-recipient-" (name)} name=(name) value=(value) type=(kind) required[required] maxlength=(max);
                        }
                    }
                    button .button.is-link type="submit" { "Créer et rattacher le forfait" }
                }
            }
        } }
    };
    page(
        "Rapprocher un forfait - PowPow",
        prefix,
        &NavKind::Standard,
        "today",
        html! {},
        content,
        html! {},
    )
}

fn recipient_candidate(
    prefix: &str,
    pass: &RecipientReview,
    candidate: &RecipientCandidate,
    endpoint: &str,
) -> Markup {
    let person = &candidate.person;
    html! {
        article .box data-candidate-id=(person.id) {
            h2 .title.is-5 {
                a href={(prefix) "/person/" (person.id)} { (person.fields.first_name) " " (person.fields.last_name) }
            }
            p { (person.fields.email) }
            p .mt-2 { "Dernière adhésion : " (super::membership_season_pill(person.latest_season, pass.season)) }
            @if candidate.previous_payer {
                p .mt-2 { span .tag.is-info { "Ce payeur a déjà payé pour cette personne" } }
            }
            @if let Some(name) = &person.historical_name { p .help { "Ancien nom : " (name) } }
            @if !person.history.is_empty() {
                details .mt-3 {
                    summary { "Adhésions précédentes" }
                    ul {
                        @for entry in &person.history {
                            li { (entry.season) " · " (entry.identity.first_name) " " (entry.identity.last_name) " · " (entry.identity.email) }
                        }
                    }
                }
            }
            form method="post" action=(endpoint) .mt-3 {
                input type="hidden" name="action" value="link";
                input type="hidden" name="expected_version" value=(pass.recipient_version);
                input type="hidden" name="staff_id" value=(person.id);
                button .button.is-link type="submit" { "Rattacher à cette personne" }
            }
        }
    }
}

pub fn season_pass_review_error(prefix: &str, id: Uuid, message: &str) -> Markup {
    page(
        "Rapprochement du forfait - PowPow",
        prefix,
        &NavKind::Standard,
        "today",
        html! {},
        html! {
            section .section { div .container {
                p .notification.is-danger role="alert" { (message) }
                a .button href={(prefix) "/season-passes/" (id) "/recipient"} { "Recharger le forfait" }
                a .button.ml-2 href={(prefix) "/today#season-pass-recipients"} { "Retour aux forfaits" }
            } }
        },
        html! {},
    )
}
