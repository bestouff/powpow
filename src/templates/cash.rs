use super::{NavKind, capitalize_words, format_phone_international, page};
use crate::models::{Cash, CashPaymentType};
use chrono::Datelike;
use maud::{Markup, html};

pub fn cash_list(
    cash_payments: &[(Cash, Option<uuid::Uuid>)],
    current_season: i16,
    prefix: &str,
) -> Markup {
    let p = prefix;
    let total_count = cash_payments.len();
    let imported_count = cash_payments
        .iter()
        .filter(|(_, staff_id)| staff_id.is_some())
        .count();
    let not_imported_count = cash_payments
        .iter()
        .filter(|(cash, staff_id)| {
            cash.payment_type == CashPaymentType::Membership && staff_id.is_none()
        })
        .count();

    let content = html! {
        section .section {
            div .container.is-fluid {
                div .level.mb-4 {
                    div .level-left {
                        h1 .title.is-3 {
                            span .icon { i .fa-solid.fa-money-bill-wave {} }
                            " Paiements espèces / chèques"
                        }
                    }
                    div .level-right {
                        a .button.is-primary href={(p) "/cash?form=1"} {
                            span .icon { i .fa-solid.fa-plus {} }
                            span { "Nouveau paiement" }
                        }
                    }
                }

                div .tags.mb-4 {
                    span .tag.is-medium { "Total: " (total_count) }
                    span .tag.is-success.is-medium { "Importés: " (imported_count) }
                    span .tag.is-warning.is-medium { "À importer: " (not_imported_count) }
                    span .tag.is-info.is-medium { "Saison: " (current_season) }
                }

                div .box {
                    div .table-container tabindex="0" role="region" aria-label="Paiements espèces et chèques" {
                        table .table.is-fullwidth.is-striped.is-hoverable {
                            thead {
                                tr {
                                    th { "Nom" }
                                    th { "Email" }
                                    th { "Téléphone" }
                                    th { "Moyen" }
                                    th { "Type" }
                                    th .has-text-right { "Montant" }
                                    th { "Date" }
                                    th { "Saison" }
                                    th { "Statut" }
                                }
                            }
                            tbody {
                                @for (cash, staff_id) in cash_payments {
                                    @let full_name = format!("{} {}", capitalize_words(&cash.first_name), capitalize_words(&cash.last_name));
                                    @let email = cash.email.as_deref().unwrap_or("\u{2014}");
                                    @let phone = cash.phone.as_deref().map_or_else(|| "\u{2014}".to_string(), format_phone_international);
                                    @let date = cash.date.format("%d/%m/%Y").to_string();
                                    @let season = cash.date.year() + i32::from(cash.date.month() >= 6);
                                    @let amount = format!("{}€", cash.amount);
                                    @let type_class = match cash.payment_type {
                                        CashPaymentType::Membership => "is-primary",
                                        CashPaymentType::Gift => "is-info",
                                        CashPaymentType::SeasonPass => "is-link",
                                        CashPaymentType::Other => "is-light",
                                    };
                                    @let (method_label, method_icon) = if cash.payment_method == "check" { ("Chèque", "fa-money-check") } else { ("Espèces", "fa-coins") };
                                    @let season_tag_class = if season == i32::from(current_season) { "is-primary" } else { "is-light" };
                                    tr {
                                        td { strong { (full_name) } }
                                        td { (email) }
                                        td { (phone) }
                                        td {
                                            span .icon-text {
                                                span .icon { i class={"fa-solid " (method_icon)} {} }
                                                span { (method_label) }
                                            }
                                        }
                                        td { span class={"tag " (type_class)} { (cash.payment_type.label()) } }
                                        td .has-text-right { strong .has-text-success { (amount) } }
                                        td { (date) }
                                        td { span class={"tag " (season_tag_class)} { (season) } }
                                        td {
                                            @if let Some(sid) = staff_id {
                                                a .tag.is-success href={(p) "/person/" (sid)} { "Importé" }
                                            } @else if cash.payment_type == CashPaymentType::Membership {
                                                a .tag.is-warning href={(p) "/cash-import/" (cash.id)} { "À importer" }
                                            } @else {
                                                span .has-text-grey { "—" }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    };

    page(
        "Paiements espèces / chèques - PowPow",
        prefix,
        &NavKind::Standard,
        "admin",
        html! {},
        content,
        html! {},
    )
}

pub fn cash_form(prefix: &str) -> Markup {
    let p = prefix;

    let content = html! {
        section .section {
            div .container.is-fluid {
                div .columns.is-centered {
                    div .column.is-6 {
                        div .level.mb-5 {
                            div .level-left {
                                h1 .title.is-3 { "Nouveau paiement" }
                            }
                            div .level-right {
                                a .button.is-light href={(p) "/cash"} {
                                    span .icon { i .fa-solid.fa-arrow-left {} }
                                    span { "Retour" }
                                }
                            }
                        }

                        div .box {
                            form method="POST" action={(p) "/cash"} {
                                div .columns {
                                    div .column {
                                        div .field {
                                            label .label { "Prénom *" }
                                            div .control {
                                                input .input type="text" name="first_name" required;
                                            }
                                        }
                                    }
                                    div .column {
                                        div .field {
                                            label .label { "Nom *" }
                                            div .control {
                                                input .input type="text" name="last_name" required;
                                            }
                                        }
                                    }
                                }

                                div .field {
                                    label .label { "Email" }
                                    div .control {
                                        input .input type="email" name="email";
                                    }
                                }

                                div .field {
                                    label .label { "Téléphone" }
                                    div .control {
                                        input .input type="tel" name="phone";
                                    }
                                }

                                div .columns {
                                    div .column {
                                        div .field {
                                            label .label { "Date *" }
                                            div .control {
                                                input .input type="date" name="date" required;
                                            }
                                        }
                                    }
                                    div .column {
                                        div .field {
                                            label .label { "Montant (euros) *" }
                                            div .control {
                                                input .input type="number" name="amount" min="1" required;
                                            }
                                        }
                                    }
                                }

                                div .field {
                                    label .label { "Moyen de paiement *" }
                                    div .control {
                                        div .select.is-fullwidth {
                                            select name="payment_method" required {
                                                option value="cash" { "Espèces" }
                                                option value="check" { "Chèque" }
                                            }
                                        }
                                    }
                                }

                                div .field {
                                    label .label for="payment-type" { "Type de paiement *" }
                                    div .control {
                                        div .select.is-fullwidth {
                                            select id="payment-type" name="payment_type" required {
                                                option value="membership" selected { "Adhésion (cotisation)" }
                                                option value="gift" { "Don" }
                                                option value="season_pass" { "Forfait saison" }
                                            }
                                        }
                                    }
                                }

                                div .field.mt-5 {
                                    div .control {
                                        button .button.is-primary.is-fullwidth type="submit" {
                                            span .icon { i .fa-solid.fa-floppy-disk {} }
                                            span { "Enregistrer le paiement" }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    };

    page(
        "Nouveau paiement - PowPow",
        prefix,
        &NavKind::Standard,
        "admin",
        html! {},
        content,
        html! {},
    )
}
