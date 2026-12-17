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
                p .subtitle { "Personnalisez les messages envoyés automatiquement par PowPow." }
                @for hook in mails::HOOKS {
                    div .box {
                        a .title.is-5 href={(prefix) "/mails/" (hook.id)} { (hook.label) }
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
                @if let Some(batch) = batch {
                    div .notification.is-success.is-light role="status" {
                        p { strong { "Modèle enregistré." } " Réenvoi du " (batch.created_at.with_timezone(&chrono::Local).format("%d/%m/%Y à %H:%M")) "." }
                        p { (batch.total) " email(s) : " (batch.sent) " envoyé(s), " (batch.total - batch.sent - batch.retrying) " en attente, " (batch.retrying) " à réessayer." }
                        @if batch.skipped > 0 { p { (batch.skipped) " destinataire(s) ignoré(s) : adresse email absente ou invalide." } }
                        @if batch.total == 0 { p { "Aucun destinataire concerné avec une adresse email valide." } }
                        @if batch.total > batch.sent {
                            p { "Les envois se poursuivent en arrière-plan ; les échecs sont réessayés automatiquement." }
                            a href={(prefix) "/mails/" (hook.id) "?resend=" (batch.id)} { "Actualiser le suivi" }
                        }
                    }
                }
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
                        button .button.is-primary type="submit" name="action" value="save" { "Enregistrer" }
                        @if mails::resend::scope(hook.id).is_some() {
                            button .button.is-link type="submit" name="action" value="save_and_resend" { "Enregistrer et renvoyer" }
                        }
                    }
                }
            } }
        },
        html! {},
    )
}
