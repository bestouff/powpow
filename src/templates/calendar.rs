use super::{NavKind, capitalize_words, page};
use crate::models::{Need, PlannedStaff, Pole, Staff};
use chrono::Datelike;
use maud::{Markup, PreEscaped, html};
use std::collections::HashMap;
use std::fmt::Write as _;

pub(super) struct StaffingStyle {
    cell: &'static str,
    pub column: &'static str,
    pub text: &'static str,
}

pub(super) fn staffing_style(need: &Need, filled: i64) -> StaffingStyle {
    if filled >= i64::from(need.quantity) {
        StaffingStyle {
            cell: "cell-ok",
            column: "cal-complete",
            text: "has-text-success",
        }
    } else if filled >= i64::from(need.minimal_quantity) {
        StaffingStyle {
            cell: "cell-warning",
            column: "cal-warning",
            text: "has-text-warning-dark",
        }
    } else {
        StaffingStyle {
            cell: "cell-deficit",
            column: "cal-danger",
            text: "has-text-danger",
        }
    }
}

pub(super) fn needs_title(need: &Need) -> String {
    if need.minimal_quantity == need.quantity {
        format!("Besoin : {}", need.quantity)
    } else {
        format!(
            "Besoin minimal : {} ; confortable : {}",
            need.minimal_quantity, need.quantity
        )
    }
}

pub(crate) fn staffing_title(
    need: &Need,
    staff: Option<&[PlannedStaff]>,
    first_half: bool,
) -> String {
    let mut title = needs_title(need);
    if let Some(staff) = staff {
        let names: Vec<_> = staff
            .iter()
            .filter(|person| {
                if first_half {
                    person.first_half
                } else {
                    person.second_half
                }
            })
            .map(|person| {
                format!(
                    "{} {}",
                    capitalize_words(&person.first_name),
                    capitalize_words(&person.last_name)
                )
            })
            .collect();
        if names.is_empty() {
            title.push_str("\n\nAucun inscrit");
        } else {
            title.push_str("\n\nInscrits :\n");
            title.push_str(&names.join("\n"));
        }
    }
    title
}

#[derive(serde::Serialize)]
struct PoleJs<'a> {
    id: uuid::Uuid,
    name: &'a str,
    slug: &'a str,
    icon: &'a str,
    default_nightly: bool,
}

#[allow(clippy::too_many_arguments)]
pub fn calendar(
    pole: &Pole,
    needs: &[Need],
    staff_list: &[Staff],
    presence: &HashMap<(uuid::Uuid, uuid::Uuid), (bool, bool)>,
    all_poles: &[Pole],
    prefix: &str,
    viewer: Option<&Staff>,
    can_manage_presence: bool,
    opening_days: &[crate::models::OpeningDay],
    show_past: bool,
    today: chrono::NaiveDate,
) -> Markup {
    let p = prefix;

    // Each half-day has its own staffing level; the column uses the lower one.
    let counts: HashMap<uuid::Uuid, (i64, i64)> = needs
        .iter()
        .map(|need| {
            let filled_first = staff_list
                .iter()
                .filter(|s| presence.get(&(need.id, s.id)).is_some_and(|(f, _)| *f))
                .count();
            let filled_second = staff_list
                .iter()
                .filter(|s| presence.get(&(need.id, s.id)).is_some_and(|(_, s)| *s))
                .count();
            (
                need.id,
                (
                    i64::try_from(filled_first).expect("staff count fits i64"),
                    i64::try_from(filled_second).expect("staff count fits i64"),
                ),
            )
        })
        .collect();

    // Build a lookup map for opening days
    let opening_map: std::collections::HashMap<chrono::NaiveDate, &crate::models::OpeningDay> =
        opening_days.iter().map(|od| (od.day, od)).collect();

    let content = html! {
        div #notification-container {}

        section .section.pt-4.pb-4 {
            div .container.is-fluid {
                h1 .title.is-4.mb-3 {
                    span .icon { i .fa-solid.fa-calendar-days {} }
                    " Planning \u{2014} " (pole.name)
                }

                div .pole-nav {
                    @for a in all_poles {
                        @let show_past_param = if show_past { "?show_past=true" } else { "" };
                        a .navbar-item.is-active[a.id == pole.id] href={(p) "/calendar/" (a.slug) (show_past_param)} {
                            span .icon { i class={"fa-solid fa-" (a.icon)} {} }
                            "\u{00a0}" (a.name)
                        }
                    }
                }

                // Toggle: show past days
                @let toggle_href = if show_past {
                    format!("{p}/calendar/{}", pole.slug)
                } else {
                    format!("{p}/calendar/{}?show_past=true", pole.slug)
                };
                div .mb-3 {
                    a .nightly-switch href=(toggle_href) style="text-decoration:none" {
                        span class={
                            "side-label" @if !show_past { " is-active" }
                        } {
                            i .fa-solid.fa-forward {} " À venir"
                        }
                        label .switch {
                            input type="checkbox" disabled checked[show_past];
                            span .check {}
                        }
                        span class={
                            "side-label" @if show_past { " is-active" }
                        } {
                            i .fa-solid.fa-clock-rotate-left {} " Tout"
                        }
                    }
                }

                div .cal-scroll tabindex="0" role="region" aria-label="Planning" {
                    table .cal-table.table.is-bordered.is-narrow.is-hoverable {
                        thead {
                            // Header row with day columns
                            tr {
                                th .cal-name-col { "Nom" }
                                @for need in needs {
                                    @let day_abbrev = need.day.format("%a").to_string();
                                    @let day_name = match day_abbrev.as_str() {
                                        "Mon" => "lun.",
                                        "Tue" => "mar.",
                                        "Wed" => "mer.",
                                        "Thu" => "jeu.",
                                        "Fri" => "ven.",
                                        "Sat" => "sam.",
                                        "Sun" => "dim.",
                                        _ => &day_abbrev,
                                    };
                                    @let day_date = need.day.format("%d/%m").to_string();
                                    @let is_sunday = need.day.weekday() == chrono::Weekday::Sun;
                                    @let is_past = need.day < today;
                                    @let is_today = need.day == today;
                                    @let (filled_first, filled_second) = counts[&need.id];
                                    @let column_style = staffing_style(need, filled_first.min(filled_second)).column;
                                    @let (first_label_h, second_label_h) = if need.nightly { ("soir", "nuit") } else { ("matin", "après-midi") };
                                    th .cal-day-col.has-text-centered.cal-sunday[is_sunday].cal-past[is_past].cal-today[is_today]
                                        class=(column_style) data-quantity=(need.quantity) data-minimal-quantity=(need.minimal_quantity)
                                        title=(needs_title(need)) {
                                        div .cal-day-name { (day_name) }
                                        div .cal-day-date { (day_date) }
                                        div .cal-day-count {
                                            span class=(staffing_style(need, filled_first).text) {
                                                (first_label_h) " "
                                                span .cal-count-filled { (filled_first) }
                                                span .cal-count-target { "/" (need.quantity) }
                                            }
                                            " "
                                            span class=(staffing_style(need, filled_second).text) {
                                                (second_label_h) " "
                                                span .cal-count-filled { (filled_second) }
                                                span .cal-count-target { "/" (need.quantity) }
                                            }
                                        }
                                    }
                                }
                            }
                            // Opening day status row
                            tr .cal-opening-row {
                                td .cal-name-col { strong { "Ouverture" } }
                                @for need in needs {
                                    @let is_sunday = need.day.weekday() == chrono::Weekday::Sun;
                                    @let is_past = need.day < today;
                                    td .has-text-centered.cal-sunday[is_sunday].cal-past[is_past] {
                                        @if let Some(od) = opening_map.get(&need.day) {
                                            @match od.status {
                                                crate::models::OpeningDayStatus::Reserved => {
                                                    span .tag.is-info { "Prévu" }
                                                },
                                                crate::models::OpeningDayStatus::Validated => {
                                                    span .tag.is-success { "Confirmé" }
                                                },
                                                crate::models::OpeningDayStatus::Canceled => {
                                                    span .tag.is-danger { "Annulé" }
                                                },
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        tbody {
                            @for staff in staff_list {
                                @let is_self = viewer.is_some_and(|viewer| staff.id == viewer.id);
                                @let can_toggle = can_manage_presence || viewer.is_some_and(|viewer| viewer.can_manage_profile(staff));
                                @let name = format!("{} {}", capitalize_words(&staff.first_name), capitalize_words(&staff.last_name));
                                tr .cal-me[is_self] {
                                    td .cal-name-col {
                                        a href={(p) "/person/" (staff.id)} { (name) }
                                    }
                                    @for need in needs {
                                        @let (first_half, second_half) = presence.get(&(need.id, staff.id)).copied().unwrap_or((false, false));
                                        @let (first_label, second_label) = if need.nightly { ("soir", "nuit") } else { ("matin", "après-midi") };
                                        @let is_active = first_half || second_half;
                                        @let is_sunday = need.day.weekday() == chrono::Weekday::Sun;
                                        @let is_past = need.day < today;
                                        @let (filled_first, filled_second) = counts[&need.id];
                                        td .cal-cell.has-text-centered.cal-active[is_active].cal-sunday[is_sunday].cal-past[is_past]
                                            class=(staffing_style(need, filled_first.min(filled_second)).column) {
                                            label .cal-check title=(if need.nightly { "Soirée" } else { "Matin" }) {
                                                input .presence-cb type="checkbox"
                                                    data-confirm-changes=(!is_self)
                                                    data-need=(need.id)
                                                    data-staff=(staff.id)
                                                    data-half="first"
                                                    checked[first_half]
                                                    disabled[!can_toggle];
                                                span { (first_label) }
                                            }
                                            label .cal-check title=(if need.nightly { "Nuit" } else { "Après-midi" }) {
                                                input .presence-cb type="checkbox"
                                                    data-confirm-changes=(!is_self)
                                                    data-need=(need.id)
                                                    data-staff=(staff.id)
                                                    data-half="second"
                                                    checked[second_half]
                                                    disabled[!can_toggle];
                                                span { (second_label) }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                // Empty messages
                @if needs.is_empty() {
                    div .notification.is-warning.is-light.mt-4 {
                        span .icon { i .fa-solid.fa-triangle-exclamation {} }
                        " Aucun besoin déclaré pour ce pôle."
                    }
                } @else if staff_list.is_empty() {
                    div .notification.is-info.is-light.mt-4 {
                        span .icon { i .fa-solid.fa-circle-info {} }
                        " Aucun bénévole assigné à ce pôle."
                    }
                }
            }
        }
    };

    let title = format!("Planning {} - PowPow", pole.name);
    page(
        &title,
        p,
        &NavKind::Standard,
        "calendar",
        html! {},
        content,
        html! {},
    )
}

/// Email-friendly variant of `render_upcoming_week`: plain HTML without Bulma/FontAwesome,
/// using Unicode symbols instead.
pub fn render_upcoming_week_email(upcoming: &[(chrono::NaiveDate, String, i16, i64)]) -> String {
    let mut html = String::new();
    if upcoming.is_empty() {
        html.push_str("<p>Aucun besoin déclaré pour les 7 prochains jours.</p>");
        return html;
    }

    let mut current_day: Option<chrono::NaiveDate> = None;
    let mut day_deficits: Vec<(String, i64)> = Vec::new();

    let flush_day = |day: chrono::NaiveDate, deficits: &[(String, i64)], out: &mut String| {
        let day_abbrev = day.format("%a").to_string();
        let day_name = match day_abbrev.as_str() {
            "Mon" => "Lundi",
            "Tue" => "Mardi",
            "Wed" => "Mercredi",
            "Thu" => "Jeudi",
            "Fri" => "Vendredi",
            "Sat" => "Samedi",
            "Sun" => "Dimanche",
            _ => &day_abbrev,
        };
        let month_names = [
            "",
            "janvier",
            "février",
            "mars",
            "avril",
            "mai",
            "juin",
            "juillet",
            "août",
            "septembre",
            "octobre",
            "novembre",
            "décembre",
        ];
        let month_name = month_names[day.month() as usize];
        let date_str = format!("{} {} {}", day_name, day.day(), month_name);

        let missing_parts: Vec<String> = deficits
            .iter()
            .filter(|(_, missing)| *missing > 0)
            .map(|(name, missing)| format!("{} {}", missing, name.to_lowercase()))
            .collect();

        if missing_parts.is_empty() {
            writeln!(out, "<p>\u{2713} <strong>{date_str}</strong> — complet</p>")
                .expect("writing to a String cannot fail");
        } else {
            writeln!(
                out,
                "<p>\u{26A0} <strong>{}</strong> — il manque {}</p>",
                date_str,
                missing_parts.join(", "),
            )
            .expect("writing to a String cannot fail");
        }
    };

    for (day, pole_name, quantity, filled) in upcoming {
        let missing = i64::from(*quantity) - filled;
        if current_day != Some(*day) {
            if let Some(prev_day) = current_day {
                flush_day(prev_day, &day_deficits, &mut html);
            }
            current_day = Some(*day);
            day_deficits.clear();
        }
        day_deficits.push((pole_name.clone(), missing.max(0)));
    }
    if let Some(prev_day) = current_day {
        flush_day(prev_day, &day_deficits, &mut html);
    }

    html
}

pub struct CalendarAccess {
    pub logged_in: bool,
    pub is_admin: bool,
    pub can_manage_operations: bool,
}

#[allow(clippy::too_many_arguments)]
pub fn calendar_editor(
    all_poles: &[Pole],
    editable_ids: &[uuid::Uuid],
    future_needs: &[(Need, i64, i64)],
    registered_staff: &HashMap<uuid::Uuid, Vec<PlannedStaff>>,
    prefix: &str,
    access: &CalendarAccess,
    opening_days: &[crate::models::OpeningDay],
    show_past: bool,
    today: chrono::NaiveDate,
) -> Markup {
    use std::collections::{BTreeMap, BTreeSet};

    let p = prefix;

    // Collect unique sorted days
    let days: Vec<chrono::NaiveDate> = {
        let mut s = BTreeSet::new();
        for (n, _, _) in future_needs {
            s.insert(n.day);
        }
        s.into_iter().collect()
    };

    // For each day, determine (has_day_need, has_night_need)
    let mut day_types: BTreeMap<chrono::NaiveDate, (bool, bool)> = BTreeMap::new();
    for (n, _, _) in future_needs {
        let entry = day_types.entry(n.day).or_insert((false, false));
        if n.nightly {
            entry.1 = true;
        } else {
            entry.0 = true;
        }
    }

    // Build needs_map: (pole_id, day) -> (&Need, h1_count, h2_count)
    let mut needs_map: HashMap<(uuid::Uuid, chrono::NaiveDate), (&Need, i64, i64)> = HashMap::new();
    for (n, h1, h2) in future_needs {
        needs_map.insert((n.pole, n.day), (n, *h1, *h2));
    }

    // French day-of-week abbreviations
    let day_abbrev = |d: chrono::NaiveDate| -> &'static str {
        match d.weekday() {
            chrono::Weekday::Mon => "lun.",
            chrono::Weekday::Tue => "mar.",
            chrono::Weekday::Wed => "mer.",
            chrono::Weekday::Thu => "jeu.",
            chrono::Weekday::Fri => "ven.",
            chrono::Weekday::Sat => "sam.",
            chrono::Weekday::Sun => "dim.",
        }
    };

    // Sub-column count for a day
    let subcols = |d: &chrono::NaiveDate| -> usize {
        let (has_day, has_night) = day_types.get(d).copied().unwrap_or((false, false));
        if has_day && has_night { 4 } else { 2 }
    };

    // Opening day map
    let opening_map: HashMap<chrono::NaiveDate, &crate::models::OpeningDay> =
        opening_days.iter().map(|od| (od.day, od)).collect();

    // Build editable pôle IDs as JSON array for JS
    let editable_json: String =
        serde_json::to_string(editable_ids).unwrap_or_else(|_| "[]".to_string());

    // Build pôle cards data as JSON for JS (used in the modal)
    let pole_cards: Vec<PoleJs<'_>> = all_poles
        .iter()
        .map(|a| PoleJs {
            id: a.id,
            name: &a.name,
            slug: &a.slug,
            icon: &a.icon,
            default_nightly: a.default_nightly,
        })
        .collect();
    let poles_json: String = super::script_json(&pole_cards);

    let extra_head = html! {
        link rel="stylesheet" href="https://cdn.jsdelivr.net/npm/bulma-calendar-js@7.1.2/dist/css/bulma-calendar.min.css" integrity="sha384-PWg6kRaCiFAMYaANyvWqUS4fYZ2uKHjaQj1BDiCnzwBvLZTVoh6TvAFYRA+QpRhT" crossorigin="anonymous";
    };

    let content = html! {
        div #notification-container {}
        script #poles-data type="application/json" { (PreEscaped(&poles_json)) }
        script #editable-data type="application/json" { (PreEscaped(&editable_json)) }

        section .section.pt-4.pb-4 {
            div .container.is-fluid {
                h1 .title.is-4.mb-3 {
                    span .icon { i .fa-solid.fa-calendar-days {} }
                    " Planning des besoins"
                }

                // Calendar links section
                @if access.logged_in {
                    div .calendar-links {
                        span .has-text-grey.mr-1.cal-label { "Plannings :" }
                        @for a in all_poles {
                            @let show_past_param = if show_past { "?show_past=true" } else { "" };
                            a .tag.is-medium.is-link.is-light href={(p) "/calendar/" (a.slug) (show_past_param)} {
                                span .icon.mr-1 { i class={"fa-solid fa-" (a.icon)} {} }
                                span { (a.name) }
                            }
                        }
                    }
                }

                // Toggle: show past days
                @let toggle_href = if show_past {
                    format!("{p}/calendar")
                } else {
                    format!("{p}/calendar?show_past=true")
                };
                div .mb-3 {
                    a .nightly-switch href=(toggle_href) style="text-decoration:none" {
                        span class={
                            "side-label" @if !show_past { " is-active" }
                        } {
                            i .fa-solid.fa-forward {} " À venir"
                        }
                        label .switch {
                            input type="checkbox" disabled checked[show_past];
                            span .check {}
                        }
                        span class={
                            "side-label" @if show_past { " is-active" }
                        } {
                            i .fa-solid.fa-clock-rotate-left {} " Tout"
                        }
                    }
                }

                // Add buttons section
                @if !editable_ids.is_empty() {
                    div .mb-4.buttons {
                        @if access.is_admin {
                            button .button.is-info #open-add-opening-day-modal {
                                span .icon { i .fa-solid.fa-sun {} }
                                span { "Ajouter des jours d'ouverture" }
                            }
                        }
                        button .button.is-primary #open-add-modal {
                            span .icon { i .fa-solid.fa-pen-to-square {} }
                            span { "Modifier des besoins en bénévoles" }
                        }
                    }
                }

                // Main table
                div .cal-scroll tabindex="0" role="region" aria-label="Planning" {
                    table .cal-table.table.is-bordered.is-narrow.is-hoverable {
                        thead {
                            // Header row 1: Pôle + date columns
                            tr {
                                th .cal-name-col rowspan="2" { "Pôle" }
                                @for d in &days {
                                    @let is_past = *d < today;
                                    @let is_today = *d == today;
                                    th class={
                                        "day-start" @if is_past { " cal-past" } @if is_today { " cal-today" }
                                    } colspan=(subcols(d)) {
                                        (day_abbrev(*d)) " " (format!("{:02}", d.day())) "/" (format!("{:02}", d.month()))
                                    }
                                }
                            }
                            // Header row 2: sub-column labels
                            tr {
                                @for d in &days {
                                    @let is_past = *d < today;
                                    @let (has_day, has_night) = day_types.get(d).copied().unwrap_or((false, false));
                                    @if has_day && has_night {
                                        th class={
                                            "day-start" @if is_past { " cal-past" }
                                        } { "matin" }
                                        th .cal-past[is_past] { "a-m" }
                                        th .cal-past[is_past] { "soir" }
                                        th .cal-past[is_past] { "nuit" }
                                    } @else if has_night {
                                        th class={
                                            "day-start" @if is_past { " cal-past" }
                                        } { "soir" }
                                        th .cal-past[is_past] { "nuit" }
                                    } @else {
                                        th class={
                                            "day-start" @if is_past { " cal-past" }
                                        } { "matin" }
                                        th .cal-past[is_past] { "a-m" }
                                    }
                                }
                            }
                            // Opening day row
                            tr .cal-opening-row {
                                td .cal-name-col { strong { "Ouverture" } }
                                @for d in &days {
                                    @let n_sub = subcols(d);
                                    @let is_past = *d < today;
                                    td class={
                                        "day-start has-text-centered" @if is_past { " cal-past" }
                                    } colspan=(n_sub) {
                                        @if let Some(od) = opening_map.get(d) {
                                            @let (tag_class, tag_label) = match od.status {
                                                crate::models::OpeningDayStatus::Reserved => ("is-info", "Prévu"),
                                                crate::models::OpeningDayStatus::Validated => ("is-success", "Confirmé"),
                                                crate::models::OpeningDayStatus::Canceled => ("is-danger", "Annulé"),
                                            };
                                            @let day_str = d.format("%Y-%m-%d").to_string();
                                            @if access.can_manage_operations && od.status == crate::models::OpeningDayStatus::Reserved {
                                                span class={"tag " (tag_class) " opening-tag is-clickable"} data-day=(day_str) { (tag_label) }
                                            } @else {
                                                span class={"tag " (tag_class)} { (tag_label) }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        tbody {
                            @if days.is_empty() {
                                tr {
                                    td .cal-name-col colspan="100%" {
                                        em { "Aucun besoin à venir. Utilisez le bouton ci-dessus pour en créer." }
                                    }
                                }
                            }
                            @for pole in all_poles {
                                tr {
                                    td .cal-name-col { (pole.name) }
                                    @for d in &days {
                                        @let (has_day, has_night) = day_types.get(d).copied().unwrap_or((false, false));
                                        @let mixed = has_day && has_night;
                                        @let n_subcols = if mixed { 4_usize } else { 2_usize };
                                        @let day_str = d.format("%Y-%m-%d").to_string();
                                        @let is_past = *d < today;
                                        @let past_cls = if is_past { " cal-past" } else { "" };
                                        @let entry = needs_map.get(&(pole.id, *d));
                                        @match entry {
                                            None => {
                                                @for idx in 0..n_subcols {
                                                    @let cls = if idx == 0 {
                                                        format!("day-cell day-start{past_cls}")
                                                    } else {
                                                        format!("day-cell{past_cls}")
                                                    };
                                                    td class=(&cls) data-day=(&day_str) {}
                                                }
                                            },
                                            Some((need, h1, h2)) => {
                                                @let qty = i64::from(need.quantity);
                                                @let pad_before = if mixed && need.nightly { 2_usize } else { 0_usize };
                                                @let pad_after = if mixed && !need.nightly { 2_usize } else { 0_usize };
                                                // Padding cells before (for nightly needs in mixed days)
                                                @for idx in 0..pad_before {
                                                    @let cls = if idx == 0 {
                                                        format!("day-cell day-start{past_cls}")
                                                    } else {
                                                        format!("day-cell{past_cls}")
                                                    };
                                                    td class=(&cls) data-day=(&day_str) {}
                                                }
                                                // First half cell
                                                @let style_h1 = staffing_style(need, *h1).cell;
                                                @let cls_h1 = if pad_before == 0 {
                                                    format!("day-cell has-text-centered {style_h1} day-start{past_cls}")
                                                } else {
                                                    format!("day-cell has-text-centered {style_h1}{past_cls}")
                                                };
                                                @let staff = access.logged_in.then(|| registered_staff.get(&need.id).map_or(&[][..], Vec::as_slice));
                                                td class=(&cls_h1) data-day=(&day_str) title=(staffing_title(need, staff, true)) {
                                                    span .cal-count-filled { (h1) }
                                                    span .cal-count-target { "/" (qty) }
                                                }
                                                // Second half cell
                                                @let style_h2 = staffing_style(need, *h2).cell;
                                                @let cls_h2 = format!("day-cell has-text-centered {style_h2}{past_cls}");
                                                td class=(&cls_h2) data-day=(&day_str) title=(staffing_title(need, staff, false)) {
                                                    span .cal-count-filled { (h2) }
                                                    span .cal-count-target { "/" (qty) }
                                                }
                                                // Padding cells after (for day needs in mixed days)
                                                @for _idx in 0..pad_after {
                                                    @let cls = format!("day-cell{past_cls}");
                                                    td class=(&cls) data-day=(&day_str) {}
                                                }
                                            },
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        // Modal: day editor (opened by clicking a cell)
        div .modal #day-modal {
            div .modal-background {}
            div .modal-card.modal-card-wide {
                header .modal-card-head {
                    p .modal-card-title #day-modal-title { "\u{2014}" }
                    button .delete aria-label="close" #close-day-modal {}
                }
                section .modal-card-body {
                    div .pole-cards #day-pole-cards {}
                }
            }
        }

        // Modal: add needs via calendar picker
        div .modal #add-modal {
            div .modal-background {}
            div .modal-card.modal-card-wide {
                header .modal-card-head {
                    p .modal-card-title { "Modifier des besoins en bénévoles" }
                    button .delete aria-label="close" #close-add-modal {}
                }
                section .modal-card-body {
                    div .editor-columns {
                        div .editor-left {
                            input type="date" #calendar-widget;
                        }
                        div .editor-right {
                            div #add-edit-panel .d-none {
                                h2 .subtitle.is-5.mb-3 #add-panel-title { "\u{2014}" }
                                div .pole-cards #add-pole-cards {}
                            }
                            div .notification.is-info.is-light #add-no-selection {
                                span .icon { i .fa-solid.fa-hand-pointer {} }
                                " Sélectionnez une date sur le calendrier."
                            }
                        }
                    }
                }
            }
        }

        // Modal: add opening day via calendar picker
        div .modal #opening-day-modal {
            div .modal-background {}
            div .modal-card.modal-card-wide {
                header .modal-card-head {
                    p .modal-card-title { "Ajouter des jours d'ouverture" }
                    button .delete aria-label="close" #close-opening-day-modal {}
                }
                section .modal-card-body {
                    p .mb-3 { "Sélectionnez le premier puis le dernier jour de la période. Pour un seul jour, sélectionnez une date puis cliquez sur Créer. Les jours d'ouverture existants seront conservés." }
                    div .has-text-centered {
                        input type="date" #opening-day-picker;
                    }
                    div .mt-4.has-text-centered.d-none #opening-day-confirm {
                        p .mb-3 #opening-day-confirm-text {}
                        p .mb-3 { "Ces besoins seront appliqués à chaque nouveau jour. Indiquez 0 pour un rôle sans besoin." }
                        div .pole-cards.has-text-left.mb-4 #opening-day-needs {
                            @for pole in all_poles {
                                div .pole-card data-pole-id=(pole.id) {
                                    div .card-title { (pole.name) }
                                    div .field {
                                        label .label.is-small {
                                            "Besoin confortable"
                                            input .input.is-small.opening-qty type="number" min="0" max="32767" step="1" required
                                                value=(pole.opening_day_typical_needed);
                                        }
                                    }
                                    div .field {
                                        label .label.is-small {
                                            "Besoin minimal"
                                            input .input.is-small.opening-minimal type="number" min="0" max="32767" step="1" required
                                                value=(pole.opening_day_minimal_needed);
                                        }
                                    }
                                    label .checkbox {
                                        input .opening-nightly type="checkbox" checked[pole.default_nightly];
                                        " Nocturne"
                                    }
                                }
                            }
                        }
                        button .button.is-info #opening-day-submit {
                            span .icon { i .fa-solid.fa-check {} }
                            span { "Créer les jours d'ouverture" }
                        }
                    }
                }
            }
        }

        // Modal: Go / NoGo for a reserved opening day
        @if access.can_manage_operations {
            div .modal #gonogo-modal {
                div .modal-background {}
                div .modal-card.modal-card-small {
                    header .modal-card-head {
                        p .modal-card-title #gonogo-title { "\u{2014}" }
                        button .delete aria-label="close" #close-gonogo-modal {}
                    }
                    section .modal-card-body.has-text-centered {
                        p .mb-4 { "Que souhaitez-vous faire pour cette journée ?" }
                        div .buttons.is-centered {
                            button .button.is-success.is-medium #gonogo-go {
                                span .icon { i .fa-solid.fa-circle-check {} }
                                span { "Go" }
                            }
                            button .button.is-danger.is-medium #gonogo-nogo {
                                span .icon { i .fa-solid.fa-circle-xmark {} }
                                span { "NO Go" }
                            }
                            button .button.is-medium #gonogo-cancel {
                                span { "Ne rien faire" }
                            }
                        }
                    }
                }
            }
        }
    };

    let extra_scripts = html! {
        script src="https://cdn.jsdelivr.net/npm/bulma-calendar-js@7.1.2/dist/js/bulma-calendar.min.js" integrity="sha384-onqOHSNjpIlm1BKqzaATbU2MGaNgk2Mam/76Tibn5+DBk35hQcm2NKYQP2hD/7EF" crossorigin="anonymous" {}
    };

    page(
        "Gestion des besoins - PowPow",
        prefix,
        &NavKind::Standard,
        "calendar",
        extra_head,
        content,
        extra_scripts,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn staffing_colours_include_the_minimal_boundary_and_exclude_the_comfortable_boundary() {
        let mut need = Need {
            id: uuid::Uuid::nil(),
            day: "2030-01-01".parse().unwrap(),
            pole: uuid::Uuid::nil(),
            quantity: 4,
            minimal_quantity: 2,
            nightly: false,
        };
        for (count, expected) in [
            (0, "cell-deficit"),
            (1, "cell-deficit"),
            (2, "cell-warning"),
            (3, "cell-warning"),
            (4, "cell-ok"),
            (5, "cell-ok"),
        ] {
            assert_eq!(staffing_style(&need, count).cell, expected);
        }
        need.minimal_quantity = 4;
        assert_eq!(staffing_style(&need, 3).cell, "cell-deficit");
        assert_eq!(staffing_style(&need, 4).cell, "cell-ok");
        need.minimal_quantity = 0;
        assert_eq!(staffing_style(&need, 0).cell, "cell-warning");
        need.quantity = 0;
        assert_eq!(staffing_style(&need, 0).cell, "cell-ok");
    }
}
