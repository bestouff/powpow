use chrono::{Local, NaiveDate};
use maud::{Markup, html};

use super::{NavKind, page};
use crate::{
    forecast::Forecast,
    models::{
        Equipment, EquipmentStatus, EquipmentType, OpeningDayStatus, PoleDayPlanning, SeasonPass,
    },
};

pub struct TodayPage<'a> {
    pub today: NaiveDate,
    pub planning: &'a [PoleDayPlanning],
    pub opening_status: Option<OpeningDayStatus>,
    pub equipments: &'a [Equipment],
    pub forecast: Option<&'a Forecast>,
    pub tomorrow_pdf: Option<NaiveDate>,
    pub can_manage_operations: bool,
    pub season_passes: &'a [SeasonPass],
    pub season: i16,
    pub can_handle_cash: bool,
    pub can_review_passes: bool,
}

pub fn today_page(prefix: &str, data: &TodayPage<'_>) -> Markup {
    let &TodayPage {
        today,
        planning,
        opening_status,
        equipments,
        forecast,
        tomorrow_pdf,
        can_manage_operations,
        season_passes,
        season,
        can_handle_cash,
        can_review_passes,
    } = data;
    let content = html! {
        div #notification-container {}
        section .section #today-page {
            div .container {
                div .level {
                    div .level-left {
                        div {
                            h1 .title { "Infos du jour" }
                            p .subtitle {
                                time datetime=(today) { (today.format("%d/%m/%Y")) }
                            }
                        }
                    }
                }
                @if let Some(status) = opening_status {
                    @let (class, label) = match status {
                        OpeningDayStatus::Reserved => ("is-warning", "Ouverture prévue, à confirmer."),
                        OpeningDayStatus::Validated => ("is-success", "Ouverture confirmée."),
                        OpeningDayStatus::Canceled => ("is-danger", "Journée d'ouverture annulée."),
                    };
                    div class={"notification is-light " (class)} { (label) }
                }
                div .columns.is-multiline.today-summary.mb-5 {
                    div .column.is-full-tablet.is-one-third-desktop {
                        (weather(forecast))
                    }
                    @for kind in [EquipmentType::SkiSlope, EquipmentType::SkiTow] {
                        div .column.is-half-tablet.is-one-third-desktop {
                            (equipment_status(prefix, equipments, kind, can_manage_operations))
                        }
                    }
                }
                h2 .title.is-4 { "Planning du jour" }
                @if planning.is_empty() {
                    div .notification.is-light { "Aucun pôle prévu aujourd'hui." }
                } @else {
                    div .columns.is-multiline {
                        @for pole in planning {
                            div .column.is-half-desktop {
                                article .box {
                                    h3 .title.is-5 {
                                        a href={(prefix) "/calendar/" (pole.pole_slug)} {
                                            span .icon.mr-1 { i class={"fa-solid fa-" (pole.pole_icon)} {} }
                                            (pole.pole_name)
                                        }
                                    }
                                    div .columns {
                                        (shift(pole, true, prefix))
                                        (shift(pole, false, prefix))
                                    }
                                }
                            }
                        }
                    }
                }
                div .buttons.today-planning-downloads {
                    (pdf_button(prefix, (!planning.is_empty()).then_some(today), "Planning d’aujourd’hui (PDF)", "Pas d’activité aujourd’hui"))
                    (pdf_button(prefix, tomorrow_pdf, "Planning de demain (PDF)", "Pas d’activité demain"))
                }
                (pass_recipients(prefix, season_passes, season, can_handle_cash, can_review_passes))
            }
        }
    };
    page(
        "Infos du jour - PowPow",
        prefix,
        &NavKind::Standard,
        "today",
        html! {},
        content,
        html! {},
    )
}

pub fn pass_recipients(
    prefix: &str,
    passes: &[SeasonPass],
    season: i16,
    can_handle_cash: bool,
    can_review_passes: bool,
) -> Markup {
    html! {
        section #season-pass-recipients .mt-6 {
            h2 .title.is-4 { "Forfaits saison " (season) }
            @if can_handle_cash {
                a .button.is-link.is-outlined.mb-4 href={(prefix) "/cash"} { "Paiements espèces / chèques" }
            }
            @if passes.is_empty() {
                p .has-text-grey { "Aucun forfait pour cette saison." }
            } @else {
                div .table-container {
                    table .table.is-fullwidth {
                        thead { tr {
                            th scope="col" { "Bénéficiaire" }
                            th scope="col" { "Email" }
                            th scope="col" { "Saison" }
                            th scope="col" { "Date d'achat" }
                            th scope="col" { "Tarif" }
                            th scope="col" { "Code promo" }
                            th scope="col" { "Dernière adhésion" }
                            th scope="col" { "Inscrit au planning cette saison" }
                            th scope="col" { "Imprimé" }
                        } }
                        tbody {
                            @for pass in passes {
                                tr .season-pass-printed[pass.printed] data-pass-id=(pass.id)
                                    data-purchased-at=(pass.purchased_at.map_or_else(String::new, |date| date.timestamp_millis().to_string())) {
                                    td {
                                        @if let Some(userid) = pass.userid {
                                            a href={(prefix) "/person/" (userid)} { (pass.first_name) " " (pass.last_name) }
                                        } @else {
                                            @if pass.first_name.is_empty() && pass.last_name.is_empty() {
                                                "Bénéficiaire non renseigné"
                                            } @else {
                                                (pass.first_name) " " (pass.last_name)
                                            }
                                            " " span .tag.is-warning title=(pass.review_reason.as_deref().unwrap_or("Bénéficiaire à identifier")) { "À rapprocher" }
                                        }
                                        @if can_review_passes {
                                            " " a .is-size-7 href={(prefix) "/season-passes/" (pass.id) "/recipient"} {
                                                (if pass.userid.is_some() { "Corriger" } else { "Rapprocher" })
                                            }
                                        }
                                    }
                                    td { @if pass.email.is_empty() { "—" } @else { (pass.email) } }
                                    td { (pass.season) }
                                    td { (super::season_passes::purchase_date(pass.purchased_at)) }
                                    td { (pass.tariff) }
                                    td { (pass.promo.as_deref().unwrap_or("—")) }
                                    td {
                                        @if pass.userid.is_some() {
                                            (super::membership_season_pill(pass.latest_membership_season, season))
                                        } @else {
                                            span .tag.is-light title="Bénéficiaire à identifier" { "?" }
                                        }
                                    }
                                    td {
                                        @if pass.userid.is_none() {
                                            span .tag.is-light title="Bénéficiaire à identifier" { "?" }
                                        } @else {
                                            @let planning_class = if pass.registered_this_season {
                                                "is-success"
                                            } else if pass.promo.as_deref().is_some_and(|code| !code.trim().is_empty()) {
                                                "is-danger"
                                            } else {
                                                "is-light"
                                            };
                                            span class={"tag " (planning_class)} {
                                                (if pass.registered_this_season { "Oui" } else { "Non" })
                                            }
                                        }
                                    }
                                    td {
                                        input .season-pass-print type="checkbox" checked[pass.printed] disabled[!can_handle_cash]
                                            aria-label={"Forfait imprimé : " (pass.first_name) " " (pass.last_name)};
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

fn pdf_button(prefix: &str, day: Option<NaiveDate>, label: &str, empty_label: &str) -> Markup {
    html! {
        @if let Some(day) = day {
            a .button.is-link.is-outlined href={(prefix) "/calendar/pdf/" (day)} download {
                span .icon { i .fa-solid.fa-file-pdf aria-hidden="true" {} }
                span { (label) }
            }
        } @else {
            button .button.is-light type="button" disabled { (empty_label) }
        }
    }
}

fn weather(forecast: Option<&Forecast>) -> Markup {
    html! {
        section .box #today-forecast {
            h2 .title.is-5 { "Prévisions météo" }
            p .subtitle.is-6 { "Saint-Hilaire · 1 200 m" }
            @if let Some(forecast) = forecast {
                @let (icon, label) = weather_condition(forecast.weather_code);
                p .is-size-5.mb-4 {
                    span .icon.mr-2 { i class={"fa-solid fa-" (icon)} aria-hidden="true" {} }
                    (label)
                }
                dl .today-forecast-values {
                    @for (label, value, unit) in [
                        ("Minimum", forecast.temperature_min_c, "°C"),
                        ("Maximum", forecast.temperature_max_c, "°C"),
                        ("Précipitations", forecast.precipitation_mm, "mm"),
                        ("Neige fraîche", forecast.snowfall_cm, "cm"),
                        ("Vent max.", forecast.wind_max_kmh, "km/h"),
                        ("Rafales max.", forecast.gust_max_kmh, "km/h"),
                    ] {
                        @if let Some(value) = value {
                            div {
                                dt .is-size-7.has-text-grey { (label) }
                                dd .has-text-weight-semibold { (format!("{value:.1}").replace('.', ",")) " " (unit) }
                            }
                        }
                    }
                }
                p .help.mt-4 {
                    a href="https://open-meteo.com/" { "Open-Meteo" }
                    " · actualisé à "
                    time datetime=(forecast.fetched_at.to_rfc3339()) {
                        (forecast.fetched_at.with_timezone(&Local).format("%H:%M"))
                    }
                }
            } @else {
                p .has-text-grey { "Prévisions temporairement indisponibles." }
            }
        }
    }
}

fn weather_condition(code: Option<u8>) -> (&'static str, &'static str) {
    match code {
        Some(0) => ("sun", "Ciel dégagé"),
        Some(1) => ("cloud-sun", "Peu nuageux"),
        Some(2) => ("cloud-sun", "Partiellement nuageux"),
        Some(3) => ("cloud", "Couvert"),
        Some(45 | 48) => ("smog", "Brouillard"),
        Some(51..=55) => ("cloud-rain", "Bruine"),
        Some(56 | 57 | 66 | 67) => ("cloud-rain", "Précipitations verglaçantes"),
        Some(61..=65) => ("cloud-rain", "Pluie"),
        Some(71..=77 | 85 | 86) => ("snowflake", "Neige"),
        Some(80..=82) => ("cloud-showers-heavy", "Averses"),
        Some(95..=99) => ("cloud-bolt", "Orages"),
        _ => ("cloud-sun", "Prévisions du jour"),
    }
}

fn equipment_status(
    prefix: &str,
    equipments: &[Equipment],
    kind: EquipmentType,
    can_manage_operations: bool,
) -> Markup {
    let equipments: Vec<_> = equipments
        .iter()
        .filter(|equipment| equipment.kind == kind)
        .collect();
    let open = equipments
        .iter()
        .filter(|equipment| equipment.status == EquipmentStatus::Open)
        .count();
    let partial = equipments
        .iter()
        .filter(|equipment| equipment.status == EquipmentStatus::Partial)
        .count();
    let (title, opened, partially_opened) = match kind {
        EquipmentType::SkiSlope => ("Pistes", "ouvertes", "partielles"),
        EquipmentType::SkiTow => ("Téléskis", "ouverts", "partiels"),
    };
    html! {
        section .box {
            h2 .title.is-5 { (title) }
            @if equipments.is_empty() {
                p .has-text-grey { "Aucun équipement renseigné." }
            } @else {
                p .subtitle.is-6.today-equipment-count data-opened=(opened) data-partial=(partially_opened) {
                    (open) " / " (equipments.len()) " " (opened)
                    @if partial > 0 { " · " (partial) " " (partially_opened) }
                }
                ul .today-equipment-list {
                    @for equipment in equipments {
                        @let class = match equipment.status {
                            EquipmentStatus::Open => "is-success",
                            EquipmentStatus::Partial => "is-warning",
                            EquipmentStatus::Closed => "is-danger",
                        };
                        li .today-equipment-row {
                            span .today-equipment-name {
                                @if let Some(difficulty) = equipment.difficulty {
                                    span .difficulty-dot style={"background:" (difficulty.css_color())} {}
                                }
                                (equipment.name)
                            }
                            @if can_manage_operations {
                                (super::admin::equipment_status_button(prefix, equipment))
                            } @else {
                                span class={"tag " (class)} {
                                    @match kind {
                                        EquipmentType::SkiSlope => (equipment.status.label_piste()),
                                        EquipmentType::SkiTow => (equipment.status.label_tow()),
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

fn shift(pole: &PoleDayPlanning, first_half: bool, prefix: &str) -> Markup {
    let label = match (pole.nightly, first_half) {
        (false, true) => "Matin",
        (false, false) => "Après-midi",
        (true, true) => "Soirée",
        (true, false) => "Nuit",
    };
    let staff: Vec<_> = pole
        .staff
        .iter()
        .filter(|staff| {
            if first_half {
                staff.first_half
            } else {
                staff.second_half
            }
        })
        .collect();
    html! {
        section .column {
            h4 .title.is-6 { (label) }
            @if staff.is_empty() {
                p .has-text-grey { "Aucun bénévole inscrit." }
            } @else {
                ul {
                    @for member in staff {
                        li .mb-2 {
                            a href={(prefix) "/person/" (member.id)} { (member.first_name) " " (member.last_name) }
                        }
                    }
                }
            }
        }
    }
}
