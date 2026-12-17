use super::{NavKind, markdown_editor, page};
use crate::mails::{self, Template};
use maud::{Markup, html};

pub fn list(prefix: &str) -> Markup {
    page(
        "Modèles d’emails",
        prefix,
        &NavKind::Standard,
        "admin",
        html! {},
        html! {
            section .section { div .container {
                a .button.is-light.mb-4 href={(prefix) "/admin"} { "Administration" }
                h1 .title { "Modèles d’emails" }
                p .subtitle { "Préparez une newsletter ou personnalisez les messages automatiques de PowPow." }
                @for hook in mails::HOOKS {
                    div class=(if hook.id == "newsletter" { "box notification is-info is-light" } else { "box" }) {
                        a .title.is-5 href={(prefix) "/mails/" (hook.id)} { (hook.label) }
                        @if hook.id == "newsletter" { span .tag.is-info.ml-3 { "Envoi ponctuel" } }
                        p .mt-2 { (hook.description) }
                    }
                }
            } }
        },
        html! {},
    )
}

pub fn edit(
    prefix: &str,
    template: &Template,
    error: Option<&str>,
    resend_id: uuid::Uuid,
    batch: Option<&crate::database::mails::resends::Status>,
    saved: bool,
) -> Markup {
    let hook = mails::hook(&template.hook).expect("known hook");
    page(
        "Modifier un email",
        prefix,
        &NavKind::Standard,
        "admin",
        html! {},
        html! {
            section .section { div .container {
                a .button.is-light.mb-4 href={(prefix) "/mails"} { "Tous les modèles" }
                h1 .title { (hook.label) }
                p .subtitle { (hook.description) }
                @if let Some(error) = error { p .notification.is-danger role="alert" { (error) } }
                @if saved && hook.id == "newsletter" && batch.is_none() {
                    p .notification.is-success.is-light role="status" {
                        "Brouillon enregistré. Les autres administrateurs peuvent le relire et le modifier sur cette page. Aucun email n’a été mis en envoi."
                    }
                }
                @if let Some(batch) = batch {
                    div .notification.is-success.is-light role="status" {
                        p {
                            strong { @if hook.id == "newsletter" { "Newsletter enregistrée pour un envoi unique." } @else { "Modèle enregistré." } }
                            " Envoi du " (batch.created_at.with_timezone(&chrono::Local).format("%d/%m/%Y à %H:%M")) "."
                        }
                        @if let Some(audience) = batch.audience { p { strong { "Destinataires : " } (audience.label()) } }
                        p { (batch.total) " email(s) : " (batch.sent) " envoyé(s), " (batch.total - batch.sent - batch.retrying) " en attente, " (batch.retrying) " à réessayer." }
                        @if batch.skipped > 0 { p { (batch.skipped) " destinataire(s) ignoré(s) : adresse email absente ou invalide." } }
                        @if batch.total == 0 { p { "Aucun destinataire concerné avec une adresse email valide." } }
                        @if batch.total > batch.sent {
                            p { "Les envois se poursuivent en arrière-plan ; les échecs sont réessayés automatiquement." }
                            a href={(prefix) "/mails/" (hook.id) "?resend=" (batch.id)} { "Actualiser le suivi" }
                        }
                    }
                }
                @if hook.id == "newsletter" && batch.is_some() {
                    a .button.is-info href={(prefix) "/mails/newsletter"} { "Revenir au brouillon" }
                } @else {
                    form method="POST" action={(prefix) "/mails/" (hook.id)} data-mail-hook=(hook.id) {
                        input type="hidden" name="resend_id" value=(resend_id);
                        div .field {
                            label .label for="mail-subject" { "Objet" }
                            input .input id="mail-subject" name="subject" value=(&template.subject) required maxlength="500";
                        }
                        details .box {
                            summary { "Variables disponibles" }
                            p .help { "Copiez une variable avec ses doubles accolades, par exemple : Bonjour {{first_name}} {{last_name}}. Les blocs doivent être seuls dans un paragraphe, entourés de lignes vides. L’aperçu utilise des données fictives." }
                            p .help { "Les noms sont ceux du destinataire. Pour une notification à une adresse familiale partagée, les prénoms peuvent être regroupés. Si le destinataire n’a pas de fiche personnelle (formulaire de contact), le prénom et le nom de famille sont vides." }
                            ul {
                                @for (key, description) in mails::COMMON.iter().chain(hook.variables) {
                                    li { code { "{{" (key) "}}" } " — " (description) }
                                }
                            }
                        }
                        div .field {
                            label .label for="mail-body" { "Contenu" }
                            (markdown_editor::editor("mail-body", "body", &template.body))
                        }
                        p .help.mb-4 data-mail-subject-preview aria-live="polite" {}
                        @if let Some(scope) = mails::resend::scope(hook.id) {
                            p .help.mb-3 { strong { "Destinataires du réenvoi : " } (scope) }
                        }
                        div .buttons {
                            button .button.is-primary type="submit" name="action" value="save" {
                                @if hook.id == "newsletter" { "Enregistrer le brouillon" } @else { "Enregistrer" }
                            }
                            @if mails::resend::scope(hook.id).is_some() {
                                button .button.is-link type="submit" name="action" value="save_and_resend" { "Enregistrer et renvoyer" }
                            }
                        }
                        @if hook.id == "newsletter" {
                            p .help.mb-4 { "Le brouillon est partagé entre les administrateurs. Enregistrez-le pour le faire relire, ou choisissez un groupe ci-dessous pour enregistrer et envoyer ce message une seule fois. Un seul email par adresse, avec les noms regroupés pour les familles. Les adresses absentes ou invalides sont ignorées." }
                            h2 .title.is-5 { "Enregistrer et envoyer à…" }
                            @for audience in mails::newsletter::Audience::ALL {
                                div .box {
                                    p .has-text-weight-semibold { (audience.label()) }
                                    p .mb-3 { (audience.description()) }
                                    button .button.is-info type="submit" name="action" value=(audience.action()) aria-label={"Envoyer — " (audience.label())} { "Envoyer à ce groupe" }
                                }
                            }
                        }
                    }
                }
            } }
        },
        html! {},
    )
}
