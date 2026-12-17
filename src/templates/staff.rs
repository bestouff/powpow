use super::{
    NavKind, TodoItem,
    calendar::{staffing_style, staffing_title},
    capitalize_words, format_phone_international, page,
};
use crate::models::{Pole, Qualification, Role, Session, Staff, StaffQualif};
use chrono::Datelike;
use maud::{Markup, PreEscaped, html};

/// Check if a qualification is expired given its duration (years) and obtained date.
/// Returns `true` if expired, `false` if still valid or lifelong.
fn is_qualification_expired(qual: &Qualification, obtained_date: chrono::NaiveDate) -> bool {
    crate::qualifications::expired(obtained_date, qual.duration)
}

/// Give a short human-readable description of a device from its User-Agent
/// header (e.g. "Chrome sur Windows"), falling back to the raw User-Agent when
/// nothing can be recognized.
fn describe_user_agent(user_agent: Option<&str>) -> String {
    let Some(ua) = user_agent else {
        return "Navigateur inconnu".to_string();
    };
    let lower = ua.to_lowercase();

    let browser = if lower.contains("edg/") || lower.contains("edgios") {
        "Edge"
    } else if lower.contains("opr/") || lower.contains("opera") {
        "Opera"
    } else if lower.contains("samsungbrowser") {
        "Samsung Internet"
    } else if lower.contains("chrome") {
        "Chrome"
    } else if lower.contains("crios") {
        "Chrome iOS"
    } else if lower.contains("fxios") {
        "Firefox iOS"
    } else if lower.contains("firefox") {
        "Firefox"
    } else if lower.contains("safari") {
        "Safari"
    } else if lower.contains("bot") {
        "Bot"
    } else {
        ua.trim_end_matches(|c: char| c.is_whitespace())
    };

    let os = if lower.contains("windows") {
        "Windows"
    } else if lower.contains("android") {
        "Android"
    } else if lower.contains("iphone") || lower.contains("ipad") || lower.contains("iph os") {
        "iOS"
    } else if lower.contains("mac os") || lower.contains("macos") || lower.contains("macintosh") {
        "macOS"
    } else if lower.contains("linux") {
        "Linux"
    } else {
        ""
    };

    if os.is_empty() {
        browser.to_string()
    } else {
        format!("{browser} sur {os}")
    }
}

fn staff_filter_label(icon: &str, label: &str, filter: &str) -> Markup {
    html! {
        button .staff-filter.staff-column-filter type="button" data-filter=(filter)
            aria-label=(label) aria-pressed="false" title={"Filtrer : " (label)} {
            span .icon aria-hidden="true" { i class={"fa-solid fa-" (icon)} {} }
            span .staff-column-text { (label) }
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn staff_list(
    staff_with_seasons: &[(Staff, Option<i16>)],
    poles: &[Pole],
    roles: &[Role],
    qualifications: &[Qualification],
    staff_qualifs: &[StaffQualif],
    current_members: &std::collections::HashSet<uuid::Uuid>,
    current_season: i16,
    prefix: &str,
    show_contact: bool,
) -> Markup {
    let p = prefix;
    let count_all = staff_with_seasons.len();
    let count_members = staff_with_seasons
        .iter()
        .filter(|(staff, _)| current_members.contains(&staff.id))
        .count();
    let count_volunteers = staff_with_seasons
        .iter()
        .filter(|(staff, _)| {
            current_members.contains(&staff.id) && roles.iter().any(|r| r.staff == staff.id)
        })
        .count();
    let count_chiefs = staff_with_seasons
        .iter()
        .filter(|(staff, _)| {
            current_members.contains(&staff.id)
                && roles.iter().any(|r| r.staff == staff.id && r.chief)
        })
        .count();

    let extra_head = html! {};

    let content = html! {
        section .section.staff-page {
            div .container.is-fluid {
                div .level.mb-4 {
                    div .level-left {
                        h1 .title.is-3 {
                            span .icon { i .fa-solid.fa-user-group {} }
                            " Liste des Staff"
                        }
                    }
                    div .level-right {
                        div .tags {
                            span .tag.is-light.is-medium { (count_all) " Personnes" }
                            span .tag.is-success.is-medium { (count_members) " Adhérents à jour" }
                            span .tag.is-info.is-medium { (count_volunteers) " Bénévoles" }
                            span .tag.is-warning.is-medium { (count_chiefs) " Chefs" }
                        }
                    }
                }

                p #staff-table-help .help.mb-3 {
                    "Cliquez sur Dernière saison, un pôle, Admin ou Formations pour filtrer. Les filtres se combinent ; cliquez à nouveau pour les retirer. Survolez une icône d’en-tête pour afficher son intitulé."
                }

                div .is-flex.is-align-items-center.mb-3 {
                    span #staff-filter-count role="status" aria-live="polite" { (count_all) " personnes affichées sur " (count_all) }
                    button #staff-filter-reset .button.is-small.is-light.ml-3.d-none type="button" { "Réinitialiser les filtres" }
                }

                div .box.staff-table-box {
                    div .table-container.staff-table tabindex="0" role="region"
                        aria-label="Liste des Staff" aria-describedby="staff-table-help" {
                        table #staff-list-table .table.is-fullwidth.is-striped.is-hoverable {
                            thead {
                                tr {
                                    th .sticky-col scope="col" { "Nom" }
                                    th .has-text-centered.pole-col.staff-season scope="col" {
                                        (staff_filter_label("calendar-days", "Dernière saison", "membership"))
                                    }
                                    @for pole in poles {
                                        th .has-text-centered.pole-col scope="col" {
                                            (staff_filter_label(&pole.icon, &pole.name, &format!("pole:{}", pole.id)))
                                        }
                                    }
                                    th .has-text-centered.pole-col scope="col" {
                                        (staff_filter_label("user-shield", "Admin", "admin"))
                                    }
                                    @if !qualifications.is_empty() {
                                        th scope="col" {
                                            button .staff-filter type="button" data-filter="qualifications" aria-pressed="false" { "Formations" }
                                        }
                                    }
                                    @if show_contact {
                                        th scope="col" { "Email" }
                                        th scope="col" { "Téléphone" }
                                    }
                                    th scope="col" { "Commentaire" }
                                }
                            }
                            tbody {
                                @for (staff, latest_season) in staff_with_seasons {
                                    @let staff_poles = roles.iter().filter(|role| role.staff == staff.id)
                                        .map(|role| role.pole.to_string()).collect::<Vec<_>>().join(",");
                                    tr data-current-member=(current_members.contains(&staff.id))
                                        data-poles=(staff_poles)
                                        data-is-admin=(staff.is_admin || staff.is_god)
                                        data-has-qualifications=(staff_qualifs.iter().any(|qualification| qualification.staff == staff.id)) {
                                        td .sticky-col {
                                            a href={(p) "/person/" (staff.id)} {
                                                strong { (staff.first_name) " " (staff.last_name) }
                                            }
                                        }
                                        td .has-text-centered.staff-season {
                                            (super::membership_season_pill(*latest_season, current_season))
                                        }
                                        @for pole in poles {
                                            @let role = roles.iter().find(|r| r.staff == staff.id && r.pole == pole.id);
                                            @if let Some(r) = role {
                                                @if r.chief {
                                                    td .has-text-centered.pole-col.has-background-warning title="Chef" {
                                                        span .icon.has-text-black aria-hidden="true" { i .fa-solid.fa-crown {} }
                                                        span .is-sr-only { "Chef" }
                                                    }
                                                } @else if r.validated {
                                                    td .has-text-centered.pole-col.has-background-info title="Validé" {
                                                        span .icon.has-text-white aria-hidden="true" { i .fa-solid.fa-check {} }
                                                        span .is-sr-only { "Validé" }
                                                    }
                                                } @else {
                                                    td .has-text-centered.pole-col.has-background-grey title="En attente" {
                                                        span .icon.has-text-white aria-hidden="true" { i .fa-solid.fa-clock {} }
                                                        span .is-sr-only { "En attente" }
                                                    }
                                                }
                                            } @else {
                                                td .has-text-centered.pole-col {}
                                            }
                                        }
                                        // Admin column
                                        @if staff.is_god {
                                            td .has-text-centered.has-background-warning title="Super administrateur" {
                                                span .icon.has-text-black aria-hidden="true" { i .fa-solid.fa-crown {} }
                                                span .is-sr-only { "Super administrateur" }
                                            }
                                        } @else if staff.is_admin {
                                            td .has-text-centered.has-background-info title="Administrateur" {
                                                span .icon.has-text-white aria-hidden="true" { i .fa-solid.fa-check {} }
                                                span .is-sr-only { "Administrateur" }
                                            }
                                        } @else {
                                            td {}
                                        }
                                        // Formations column
                                        @if !qualifications.is_empty() {
                                            td .staff-qualifications {
                                                div .tags.is-flex-wrap-nowrap {
                                                    @for qual in qualifications {
                                                        // Find the most recent record for this staff + qualification
                                                        @let latest = staff_qualifs.iter()
                                                            .filter(|sq| sq.staff == staff.id && sq.qualification == qual.id)
                                                            .max_by_key(|sq| sq.obtained_date);
                                                        @if let Some(sq) = latest {
                                                            @let tag_class = if is_qualification_expired(qual, sq.obtained_date) { "is-danger" } else { "is-success" };
                                                            span class={
                                                                "tag " (tag_class)
                                                            } { (qual.name) }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                        @if show_contact {
                                            td .staff-contact {
                                                @if !staff.email.is_empty() {
                                                    a href={"mailto:" (staff.email)} { (staff.email) }
                                                }
                                            }
                                            td .staff-contact.staff-phone {
                                                @if let Some(phone) = staff.phone.as_deref().filter(|phone| !phone.is_empty()) {
                                                    a href={"tel:" (phone)} { (format_phone_international(phone)) }
                                                }
                                            }
                                        }
                                        td .staff-comment { (staff.comment) }
                                    }
                                }
                            }
                        }
                    }
                }

                p #staff-filter-empty .notification.is-warning.is-light.d-none { "Aucune personne ne correspond aux filtres sélectionnés." }

                aside .notification.is-info.is-light.staff-legend aria-label="Légende du tableau" {
                    p .staff-legend-items {
                        strong { "Saisons :" }
                        span .tag.is-success { "Saison courante (" (current_season) ")" }
                        span .tag.is-danger { "Autre saison" }
                        span .tag.is-light { "Aucun paiement" }
                    }
                    p .staff-legend-items.mt-2 {
                        strong { "Pôles :" }
                        span .tag.is-warning {
                            span .icon aria-hidden="true" { i .fa-solid.fa-crown {} }
                            " Chef"
                        }
                        span .tag.is-info {
                            span .icon aria-hidden="true" { i .fa-solid.fa-check {} }
                            " Validé"
                        }
                        span .tag.has-background-grey.has-text-white {
                            span .icon aria-hidden="true" { i .fa-solid.fa-clock {} }
                            " En attente"
                        }
                    }
                    div .staff-legend-items.mt-2 {
                        @for pole in poles {
                            span .icon-text {
                                span .icon aria-hidden="true" { i class={"fa-solid fa-" (pole.icon)} {} }
                                span { (pole.name) }
                            }
                        }
                    }
                    @if !qualifications.is_empty() {
                        p .staff-legend-items.mt-2 {
                            strong { "Formations :" }
                            span .tag.is-success { "Valide" }
                            span .tag.is-danger { "Expirée" }
                        }
                    }
                }
            }
        }
    };

    page(
        "Liste des Staff - PowPow",
        prefix,
        &NavKind::Standard,
        "admin",
        extra_head,
        content,
        html! {},
    )
}

#[allow(clippy::too_many_arguments)]
#[allow(clippy::fn_params_excessive_bools)]
pub fn person_detail(
    staff: &Staff,
    poles: &[Pole],
    roles: &[Role],
    current_season: i16,
    prefix: &str,
    is_self: bool,
    can_manage_profile: bool,
    is_admin: bool,
    is_god: bool,
    chief_pole_ids: &[uuid::Uuid],
    show_contact: bool,
    todos: &[TodoItem],
    payment_history: &[crate::models::PaymentHistoryEntry],
    person_calendar: &[crate::models::PersonCalendarEntry],
    registered_staff: &std::collections::HashMap<uuid::Uuid, Vec<crate::models::PlannedStaff>>,
    person_qualifications: &[(crate::models::StaffQualif, String, Option<i16>)],
    all_qualifications: &[crate::models::Qualification],
    sessions: &[Session],
    current_session_id: uuid::Uuid,
) -> Markup {
    let p = prefix;
    let can_edit_poles = can_manage_profile || is_admin;
    let can_edit_contact = is_self || is_god || (!staff.is_god && (can_manage_profile || is_admin));
    let manages_person = roles.iter().any(|role| chief_pole_ids.contains(&role.pole));
    let can_manage_qualifs = can_manage_profile || is_admin || manages_person;

    let comment_display = if staff.comment.is_empty() {
        "\u{2014}"
    } else {
        &staff.comment
    };

    let info_text = if is_admin || (can_manage_profile && !is_self) {
        "Cochez les pôles auxquels ce membre participe pour la saison en cours."
    } else if is_self {
        "Cochez les pôles auxquels vous participez pour la saison en cours."
    } else {
        "Pôles auxquels ce membre participe pour la saison en cours."
    };

    let mut whatsapp_groups: Vec<(&str, Vec<&str>)> = Vec::new();
    if can_manage_profile || is_admin {
        for pole in poles
            .iter()
            .filter(|a| roles.iter().any(|r| r.pole == a.id))
        {
            let Some(url) = pole.whatsapp_group_url.as_deref() else {
                continue;
            };
            if let Some((_, names)) = whatsapp_groups
                .iter_mut()
                .find(|(group_url, _)| *group_url == url)
            {
                names.push(&pole.name);
            } else {
                whatsapp_groups.push((url, vec![&pole.name]));
            }
        }
    }

    // Build calendar data structures
    let mut days: Vec<chrono::NaiveDate> =
        person_calendar.iter().map(|entry| entry.need.day).collect();
    days.sort();
    days.dedup();

    let mut pole_order: Vec<(uuid::Uuid, String, String, String)> = Vec::new();
    for entry in person_calendar {
        if !pole_order
            .iter()
            .any(|(id, _, _, _)| *id == entry.need.pole)
        {
            pole_order.push((
                entry.need.pole,
                entry.pole_name.clone(),
                entry.pole_slug.clone(),
                entry.pole_icon.clone(),
            ));
        }
    }

    let extra_head = html! {};

    let content = html! {
        div #notification-container {}
        div .d-none #person-data data-staff-id=(staff.id) data-confirm-changes=(!is_self) {}

        section .section {
            div .container.is-fluid {
                nav .breadcrumb aria-label="breadcrumbs" {
                    ul {
                        li { a href={(p) "/"} { "Accueil" } }
                        li { a href={(p) "/staff"} { "Staff" } }
                        li .is-active { a href="#" aria-current="page" { (staff.first_name) " " (staff.last_name) } }
                    }
                }

                // Todo box
                @if !todos.is_empty() {
                    div .box.mb-4.box-danger-accent {
                        h2 .title.is-5 {
                            span .icon.has-text-danger { i .fa-solid.fa-clipboard-list {} }
                            "\u{00a0}À faire"
                        }
                        ul .ml-2.is-unstyled {
                            @for item in todos {
                                li .mb-2 {
                                    span .{"icon has-text-" (item.color)} { i class={"fa-solid " (item.icon)} {} }
                                    (PreEscaped(&item.html))
                                }
                            }
                        }
                    }
                }

                div .columns {
                    // Left column: info + admin
                    div .column.is-one-third {
                        div .box {
                            h2 .title.is-4 {
                                span .icon { i .fa-solid.fa-user {} }
                                "\u{00a0}Informations"
                            }
                            div .content {
                                p {
                                    strong { "Nom complet:" } br;
                                    span .is-size-5 { (staff.first_name) " " (staff.last_name) }
                                }
                                // Contact section
                                @if can_edit_contact && show_contact {
                                    div .field {
                                        label .label { "Email:" }
                                        div .control.has-icons-left {
                                            input .input type="email" #edit-email value=(staff.email);
                                            span .icon.is-left { i .fa-solid.fa-envelope {} }
                                        }
                                    }
                                    div .field {
                                        label .label { "Téléphone:" }
                                        div .control.has-icons-left {
                                            input .input type="tel" #edit-phone value=(staff.phone.as_deref().unwrap_or(""));
                                            span .icon.is-left { i .fa-solid.fa-phone {} }
                                        }
                                    }
                                    div .control.mt-2 {
                                        button .button.is-small.is-info #save-contact-btn {
                                            span .icon { i .fa-solid.fa-floppy-disk {} }
                                            span { "Enregistrer" }
                                        }
                                    }
                                    p #contact-message .notification.is-info.is-light.mt-3.d-none role="status" {}
                                } @else if show_contact {
                                    p {
                                        strong { "Email:" } br;
                                        a href={"mailto:" (staff.email)} { (staff.email) }
                                    }
                                    p {
                                        strong { "Téléphone:" } br;
                                        (staff.phone.as_deref().unwrap_or("\u{2014}"))
                                    }
                                }
                                // Comment section
                                @if is_admin {
                                    div .field {
                                        label .label { "Commentaire:" }
                                        div .control {
                                            textarea .textarea #comment-input rows="3" { (comment_display) }
                                        }
                                        div .control.mt-2 {
                                            button .button.is-small.is-info #save-comment-btn {
                                                span .icon { i .fa-solid.fa-floppy-disk {} }
                                                span { "Enregistrer" }
                                            }
                                        }
                                    }
                                } @else if !staff.comment.is_empty() {
                                    p {
                                        strong { "Commentaire:" } br;
                                        (comment_display)
                                    }
                                }
                            }
                        }

                        // Admin box
                        @if is_admin {
                            div .box {
                                h2 .title.is-4 {
                                    span .icon { i .fa-solid.fa-shield-halved {} }
                                    "\u{00a0}Administration"
                                }
                                div .field.mb-3 {
                                    label .checkbox {
                                        input type="checkbox" #admin-cb checked[staff.is_admin];
                                        span .icon.has-text-warning { i .fa-solid.fa-crown {} }
                                        span { "Admin" }
                                    }
                                }
                                div .field {
                                    label .checkbox {
                                        input type="checkbox" #god-cb checked[staff.is_god];
                                        span .icon.has-text-danger { i .fa-solid.fa-hamsa {} }
                                        span { "God" }
                                    }
                            }
                        }
                    }

                        // Notifications box (self, admin only)
                        @if is_self && is_admin {
                            div .box {
                                h2 .title.is-4 {
                                    span .icon { i .fa-solid.fa-envelope {} }
                                    "\u{00a0}Notifications"
                                }
                                div .field.mb-3 {
                                    label .checkbox {
                                        input type="checkbox" #optout-import-cb checked[staff.no_import_emails];
                                        span { "Je ne veux plus recevoir de mails à propos des inscriptions à valider" }
                                    }
                                }
                                div .field {
                                    label .checkbox {
                                        input type="checkbox" #optout-weekly-cb checked[staff.no_weekly_emails];
                                        span { "Je ne veux plus recevoir de mails récapitulatif du lundi matin" }
                                    }
                                }
                            }
                        }

                        // Connected devices box (self or god)
                        @if is_self || is_god {
                            details .box.sessions-box {
                                summary .sessions-box-summary {
                                    div .is-flex.is-align-items-center {
                                        span .icon { i .fa-solid.fa-laptop {} }
                                        "\u{00a0}"
                                        span .title.is-4 { "Appareils connectés" }
                                        @if !sessions.is_empty() {
                                            span .tag.is-light.ml-2 { (sessions.len()) }
                                        }
                                    }
                                    span .icon.sessions-chevron { i .fa-solid.fa-chevron-down {} }
                                }
                                div .content.sessions-box-body {
                                    @if sessions.is_empty() {
                                        p .has-text-grey { "Aucun appareil connecté." }
                                    }
                                    @for session in sessions {
                                        @let is_current = session.id == current_session_id;
                                        div .is-flex.is-align-items-center.is-justify-content-space-between.mb-3.session-current[is_current] {
                                            div {
                                                p { strong { (describe_user_agent(session.user_agent.as_deref())) } }
                                                p .has-text-grey.is-size-7 {
                                                    @if let Some(ip) = &session.ip {
                                                        (ip) " — "
                                                    }
                                                    "dernière activité le " (session.last_seen.format("%d/%m/%Y %H:%M"))
                                                }
                                                @if is_current {
                                                    span .tag.is-success.mt-1 { "(cet appareil)" }
                                                }
                                            }
                                            @if !is_current {
                                                button .button.is-small.is-danger.is-outlined.session-delete-btn
                                                    aria-label="Déconnecter cet appareil"
                                                    title="Déconnecter"
                                                    data-session-id=(session.id) {
                                                    span .icon.is-small { i .fa-solid.fa-trash {} }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }

                        // Delete box (god only, never self)
                        @if is_god && !is_self {
                            div .box {
                                h2 .title.is-4 {
                                    span .icon.has-text-danger { i .fa-solid.fa-trash {} }
                                    "\u{00a0}Suppression"
                                }
                                div .content {
                                    p .has-text-grey { "Supprimer définitivement ce membre." }
                                }
                                button .button.is-danger.is-small #delete-staff-btn {
                                    span .icon { i .fa-solid.fa-trash {} }
                                    span { "Supprimer" }
                                }
                            }
                        }
                    }

                    // Right column: pôles + plannings + calendar
                    div .column {
                        div .box.tutorial-section #person-poles tabindex="-1" aria-labelledby="person-poles-title" {
                            h2 .title.is-4 #person-poles-title {
                                span .icon { i .fa-solid.fa-screwdriver-wrench {} }
                                "\u{00a0}Pôles (Saison " (current_season) ")"
                            }
                            div .notification.is-info.is-light.mb-4 {
                                span .icon { i .fa-solid.fa-circle-info {} }
                                " " (info_text)
                            }
                            div .poles-list {
                                @for pole in poles {
                                    @let role = roles.iter().find(|r| r.pole == pole.id);
                                    div .pole-option {
                                        label .checkbox.pole-choice {
                                            input .pole-checkbox type="checkbox"
                                                data-pole-id=(pole.id)
                                                checked[role.is_some()]
                                                disabled[!can_edit_poles];
                                            span .icon aria-hidden="true" { i class={"fa-solid fa-" (pole.icon)} {} }
                                            span .pole-name.is-size-5 { (pole.name) }
                                            @if pole.needs_validation {
                                                span .tag.is-warning.is-light.pole-validation { "Validation requise" }
                                            }
                                        }
                                        // Role options
                                        @if let Some(r) = role {
                                            @if is_admin || chief_pole_ids.contains(&pole.id) {
                                                div .ml-5.mt-1 {
                                                    @if pole.needs_validation {
                                                        label .checkbox.mr-4 {
                                                            input .role-validated-checkbox type="checkbox"
                                                                data-pole-id=(pole.id)
                                                                checked[r.validated || r.chief]
                                                                disabled[r.chief];
                                                            span .icon.has-text-info { i .fa-solid.fa-check {} }
                                                            span { "Validé" }
                                                        }
                                                    }
                                                    @if is_admin {
                                                        label .checkbox {
                                                            input .role-chief-checkbox type="checkbox"
                                                                data-pole-id=(pole.id)
                                                                checked[r.chief];
                                                            span .icon.has-text-warning { i .fa-solid.fa-crown {} }
                                                            span { "Chef" }
                                                        }
                                                    }
                                                }
                                            } @else if r.chief {
                                                span .tag.is-warning.ml-5.mt-1 {
                                                    i .fa-solid.fa-crown.mr-1 {}
                                                    " Chef"
                                                }
                                            } @else if r.validated {
                                                span .tag.is-success.ml-5.mt-1 {
                                                    i .fa-solid.fa-check.mr-1 {}
                                                    " Validé"
                                                }
                                            } @else if pole.needs_validation {
                                                span .tag.is-warning.is-light.ml-5.mt-1 {
                                                    i .fa-solid.fa-clock.mr-1 {}
                                                    " En attente de validation"
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }

                        @if !whatsapp_groups.is_empty() {
                            div .box #whatsapp-groups {
                                h2 .title.is-4 {
                                    span .icon { i .fa-solid.fa-comments {} }
                                    "\u{00a0}Groupes WhatsApp"
                                }
                                div .buttons {
                                    @for (url, names) in &whatsapp_groups {
                                        a .button.is-success.is-outlined href=(url) target="_blank" rel="noopener noreferrer" {
                                            span .icon { i .fa-solid.fa-comments {} }
                                            span { (names.join(" / ")) }
                                        }
                                    }
                                }
                            }
                        }

                        // Personal planning table
                        @if is_self || !person_calendar.is_empty() {
                            div .box.tutorial-section #person-calendar tabindex="-1" aria-labelledby="person-calendar-title" {
                                h2 .title.is-4 #person-calendar-title {
                                    span .icon { i .fa-solid.fa-calendar-days {} }
                                    @if is_self {
                                        "\u{00a0}Mes plannings"
                                    } @else {
                                        "\u{00a0}Plannings de " (staff.first_name)
                                    }
                                }
                                @if person_calendar.is_empty() {
                                    p .has-text-grey {
                                        "Aucun créneau disponible pour le moment. Choisissez vos pôles ; leurs demi-journées apparaîtront ici une fois les plannings publiés."
                                    }
                                } @else {
                                  div .content.is-small.mb-3 #person-calendar-help {
                                      p {
                                          "Chaque créneau affiche les " strong { "bénévoles inscrits / le besoin confortable" }
                                          " du pôle : 2/3 signifie 2 inscrits pour un objectif de 3. Le minimum nécessaire est indiqué sous les compteurs."
                                      }
                                      p {
                                          span .tag.is-danger.is-light { "Rouge : minimum non atteint" } " "
                                          span .tag.is-warning.is-light { "Orange : minimum atteint, renfort souhaité" } " "
                                          span .tag.is-success.is-light { "Vert : besoin confortable atteint" }
                                      }
                                      p {
                                          @if is_self { "Les cases cochées indiquent votre présence, incluse dans les compteurs." }
                                          @else { "Les cases cochées indiquent la présence de ce bénévole, incluse dans les compteurs." }
                                          " Un tiret signifie qu’aucun créneau n’est prévu pour ce pôle ce jour-là."
                                      }
                                  }
                                  div .pcal-scroll tabindex="0" role="region" aria-label="Plannings personnels" aria-describedby="person-calendar-help" {
                                    table .pcal-table.table.is-bordered.is-narrow.is-hoverable {
                                        thead {
                                            tr {
                                                th .pcal-pole-col { "Pôle" }
                                                @for day in &days {
                                                    @let day_abbrev = day.format("%a").to_string();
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
                                                    @let day_date = day.format("%d/%m").to_string();
                                                    @let is_sunday = day.weekday() == chrono::Weekday::Sun;
                                                    th .pcal-day-col.has-text-centered.pcal-sunday[is_sunday] {
                                                        div .pcal-day-name { (day_name) }
                                                        div .pcal-day-date { (day_date) }
                                                    }
                                                }
                                            }
                                            tr .cal-opening-row {
                                                th .pcal-pole-col scope="row" { "Ouverture" }
                                                @for day in &days {
                                                    @let opening_status = person_calendar.iter()
                                                        .find(|entry| entry.need.day == *day)
                                                        .and_then(|entry| entry.opening_status);
                                                    td .has-text-centered {
                                                        @if let Some(status) = opening_status {
                                                            @let (tag_class, label, title) = match status {
                                                                crate::models::OpeningDayStatus::Reserved => ("is-info", "Prévu", "Ouverture prévue, en attente du Go / No-Go"),
                                                                crate::models::OpeningDayStatus::Validated => ("is-success", "Confirmé (Go)", "Ouverture confirmée"),
                                                                crate::models::OpeningDayStatus::Canceled => ("is-danger", "Annulé (No-Go)", "Journée d’ouverture annulée"),
                                                            };
                                                            span class={"tag " (tag_class)} title=(title) { (label) }
                                                        } @else {
                                                            span .has-text-grey-light title="Aucune ouverture prévue" { "\u{2014}" }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                        tbody {
                                            @for (pole_id, pole_name, pole_slug, pole_icon) in &pole_order {
                                                tr {
                                                    td .pcal-pole-col {
                                                        a href={(p) "/calendar/" (pole_slug)} {
                                                            span .icon { i class={"fa-solid fa-" (pole_icon)} {} }
                                                            "\u{00a0}" (pole_name)
                                                        }
                                                    }
                                                    @for day in &days {
                                                        @let entry = person_calendar.iter().find(|entry| entry.need.pole == *pole_id && entry.need.day == *day);
                                                        @if let Some(entry) = entry {
                                                            @let need = &entry.need;
                                                            @let registered = registered_staff.get(&need.id).map_or(&[][..], Vec::as_slice);
                                                            @let is_active = entry.first_half || entry.second_half;
                                                            @let is_sunday = day.weekday() == chrono::Weekday::Sun;
                                                            @let can_toggle = can_manage_profile || is_admin || chief_pole_ids.contains(pole_id);
                                                            td .pcal-cell.has-text-centered.pcal-active[is_active].pcal-sunday[is_sunday]
                                                                data-quantity=(need.quantity) data-minimal-quantity=(need.minimal_quantity) {
                                                                div .pcal-shifts {
                                                                    @for (half, label, present, filled) in [
                                                                        ("first", if need.nightly { "soir" } else { "matin" }, entry.first_half, entry.filled_first),
                                                                        ("second", if need.nightly { "nuit" } else { "après-midi" }, entry.second_half, entry.filled_second),
                                                                    ] {
                                                                        div class={"pcal-shift " (staffing_style(need, filled).column)} data-half=(half) title=(staffing_title(need, Some(registered), half == "first")) {
                                                                            @if can_toggle {
                                                                                label .pcal-check {
                                                                                    input .pcal-presence-cb type="checkbox"
                                                                                        data-need=(need.id) data-staff=(staff.id) data-half=(half) checked[present];
                                                                                    span { (label) }
                                                                                }
                                                                            } @else {
                                                                                span .pcal-check {
                                                                                    @if present {
                                                                                        span .icon.has-text-success { i .fa-solid.fa-check {} }
                                                                                    } @else {
                                                                                        span .icon.has-text-grey-lighter { i .fa-solid.fa-xmark {} }
                                                                                    }
                                                                                    " " span { (label) }
                                                                                }
                                                                            }
                                                                            span class={"pcal-count " (staffing_style(need, filled).text)} aria-live="polite" {
                                                                                span .cal-count-filled { (filled) }
                                                                                span .cal-count-target { "/" (need.quantity) }
                                                                            }
                                                                        }
                                                                    }
                                                                }
                                                                div .pcal-minimum { "Minimum : " (need.minimal_quantity) " / créneau" }
                                                            }
                                                        } @else {
                                                            @let is_sunday = day.weekday() == chrono::Weekday::Sun;
                                                            td .pcal-cell.has-text-centered.has-text-grey-lighter.pcal-sunday[is_sunday] { "\u{2014}" }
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

                        // Formations box
                        @if can_manage_qualifs || !person_qualifications.is_empty() {
                            div .box.tutorial-section #person-qualifications tabindex="-1" aria-labelledby="person-qualifications-title" {
                                h2 .title.is-4 #person-qualifications-title {
                                    span .icon { i .fa-solid.fa-certificate {} }
                                    "\u{00a0}Formations"
                                }

                                @if !person_qualifications.is_empty() {
                                    div .table-container {
                                        table .table.is-striped.is-hoverable.is-fullwidth {
                                            thead {
                                                tr {
                                                    th { "Qualification" }
                                                    th { "Obtenu le" }
                                                    th { "Statut" }
                                                    th { "Justificatif" }
                                                    @if can_manage_qualifs {
                                                        th {}
                                                    }
                                                }
                                            }
                                            tbody {
                                                @for (sq, name, duration) in person_qualifications {
                                                    @let expired = crate::qualifications::expired(sq.obtained_date, *duration);
                                                    @let (tag_class, tag_text) = if expired {
                                                        ("is-danger", "Expirée")
                                                    } else if duration.is_some() {
                                                        ("is-success", "Valide")
                                                    } else {
                                                        ("is-success", "Permanent")
                                                    };
                                                    tr {
                                                        td { (name) }
                                                        td { (sq.obtained_date.format("%d/%m/%Y")) }
                                                        td {
                                                            span class={"tag " (tag_class)} { (tag_text) }
                                                            @if let Some(expiry_date) = duration.and_then(|d| crate::qualifications::expiry(sq.obtained_date, d)) {
                                                                small .ml-1.has-text-grey { " → " (expiry_date.format("%d/%m/%Y")) }
                                                            }
                                                        }
                                                        td .pq-proof-cell data-id=(sq.id) {
                                                            @if sq.has_training_proof && can_manage_qualifs {
                                                                a .button.is-small.is-info.is-outlined
                                                                    href={(p) "/staff-qualif/" (sq.id) "/proof"}
                                                                    target="_blank" {
                                                                    span .icon { i .fa-solid.fa-file-image {} }
                                                                    span { "Voir" }
                                                                }
                                                                @if can_manage_qualifs {
                                                                    button .button.is-small.is-danger.is-outlined.ml-1.pq-proof-delete-btn
                                                                        data-id=(sq.id) {
                                                                        span .icon { i .fa-solid.fa-xmark {} }
                                                                    }
                                                                }
                                                            } @else if can_manage_qualifs {
                                                                label .button.is-small.is-link.is-outlined {
                                                                    span .icon { i .fa-solid.fa-upload {} }
                                                                    span { "Ajouter" }
                                                                    input .pq-proof-upload type="file"
                                                                        data-id=(sq.id)
                                                                        accept="image/*,application/pdf"
                                                                        style="display:none";
                                                                }
                                                            } @else {
                                                                span .has-text-grey-light { "\u{2014}" }
                                                            }
                                                        }
                                                        @if can_manage_qualifs {
                                                            td {
                                                                button .button.is-small.is-danger.is-outlined.pq-delete-btn
                                                                    data-id=(sq.id) {
                                                                    span .icon { i .fa-solid.fa-trash {} }
                                                                }
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                } @else {
                                    p .has-text-grey-light.mb-4 { "Aucune qualification enregistrée" }
                                }

                                // Add form (self or admin)
                                @if can_manage_qualifs && !all_qualifications.is_empty() {
                                    hr;
                                    h3 .title.is-6 { "Ajouter une qualification" }
                                    div .columns.is-multiline {
                                        div .column.is-one-third {
                                            div .field {
                                                label .label for="pq-qual" { "Qualification" }
                                                div .control {
                                                    div .select.is-fullwidth {
                                                        select #pq-qual {
                                                            option value="" { "Choisir..." }
                                                            @for qual in all_qualifications {
                                                                option value=(qual.id) { (qual.name) }
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                        div .column.is-one-third {
                                            div .field {
                                                label .label for="pq-date" { "Date d'obtention" }
                                                div .control {
                                                    input .input #pq-date type="date"
                                                        value=(chrono::Utc::now().date_naive());
                                                }
                                            }
                                        }
                                        div .column.is-narrow {
                                            div .field {
                                                label .label { "\u{00a0}" }
                                                div .control {
                                                    button .button.is-success #add-pq-btn {
                                                        span .icon { i .fa-solid.fa-plus {} }
                                                        span { "Ajouter" }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }

                        @if can_manage_profile {
                            div .box #calendar-subscription data-staff-id=(staff.id) {
                                h2 .title.is-4 {
                                    span .icon { i .fa-solid.fa-calendar-plus {} }
                                    "\u{00a0}Abonnement au calendrier"
                                }
                                p .mb-3 { "Retrouvez vos présences dans l'agenda de votre téléphone ou ordinateur. Les événements occupent la journée et indiquent les périodes choisies." }
                                div #calendar-subscription-links .d-none {
                                    div .field {
                                        label .label for="calendar-subscription-url" { "Adresse privée du calendrier" }
                                        div .control {
                                            input .input #calendar-subscription-url type="url" readonly;
                                        }
                                    }
                                    div .buttons {
                                        a .button.is-link #calendar-subscribe-link { "S'abonner au calendrier" }
                                        button .button.is-light #calendar-copy-link type="button" { "Copier l'URL" }
                                    }
                                    p .help.mb-3 { "Pour Google Calendar / Android : ajoutez cette URL dans Google Calendar sur le Web, avec « À partir de l'URL ». Les mises à jour dépendent de votre agenda et peuvent prendre plusieurs heures." }
                                }
                                button .button.is-small.is-light #calendar-create-link type="button" disabled { "Créer le lien d'abonnement" }
                                button .button.is-small.is-light.d-none #calendar-regenerate-link type="button" { "Régénérer le lien" }
                                p .help.mt-2 { "Ce lien donne accès uniquement à ce calendrier. Le régénérer désactive l'ancien lien : il faudra remplacer l'abonnement dans vos agendas." }
                                p #calendar-subscription-message .help.mt-2 role="status" aria-live="polite" {}
                            }
                        }
                    }
                }

                // Payment history
                @if !payment_history.is_empty() {
                    div .box {
                        h2 .title.is-4 {
                            span .icon { i .fa-solid.fa-clock-rotate-left {} }
                            "\u{00a0}Historique des cotisations"
                        }
                        @for entry in payment_history {
                            @let (icon_color, icon_name) = match entry.source.as_str() {
                                "helloasso" => ("link", "fa-ticket"),
                                "check" => ("success", "fa-money-check"),
                                _ => ("warning", "fa-coins"),
                            };
                            @let date_display = entry.date.as_deref().unwrap_or("\u{2014}");
                            @let amount_display = entry.amount.map_or_else(
                                || "\u{2014}".to_string(),
                                |a| {
                                    if entry.source == "helloasso" {
                                        format!("{:.2}\u{20ac}", f64::from(a) / 100.0)
                                    } else {
                                        format!("{a}\u{20ac}")
                                    }
                                },
                            );
                            @let name = format!("{} {}", capitalize_words(&entry.first_name), capitalize_words(&entry.last_name));
                            @let email_display = entry.email.as_deref().unwrap_or("\u{2014}");
                            @let phone_display = entry.phone.as_deref().map_or_else(|| "\u{2014}".to_string(), format_phone_international);
                            @let source_label = match entry.source.as_str() {
                                "helloasso" => "HelloAsso",
                                "check" => "Chèque",
                                _ => "Liquide",
                            };
                            div .box.mb-3.p-3 {
                                div .columns.is-mobile.is-vcentered.is-multiline {
                                    div .column.is-narrow {
                                        span .{"icon has-text-" (icon_color)} { i class={"fa-solid " (icon_name)} {} }
                                    }
                                    div .column {
                                        strong { (entry.item_type) " " (source_label) }
                                        " \u{2014} Saison " (entry.season) br;
                                        span .is-size-7.has-text-grey { (date_display) " \u{2014} " (amount_display) }
                                    }
                                    div .column.is-5-tablet.is-12-mobile {
                                        span .is-size-7 { (name) } br;
                                        span .is-size-7 { (email_display) } br;
                                        span .is-size-7 { (phone_display) } br;
                                        @if let Some(ref payer) = entry.payer_email {
                                            @if entry.email.as_deref() != Some(payer.as_str()) {
                                                span .is-size-7.has-text-grey { "Payeur: " (payer) } br;
                                            }
                                        }
                                    }
                                    @if is_admin {
                                        div .column.is-narrow {
                                            button .button.is-danger.is-small.is-outlined
                                                data-payment-id=(entry.payment_id)
                                                data-staff-id=(staff.id)
                                                onclick="openUnimportModal(this)" {
                                                span .icon.is-small { i .fa-solid.fa-triangle-exclamation {} }
                                                span { "Annulation" }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                // Unimport confirmation modal (admin only)
                @if is_admin && !payment_history.is_empty() {
                    div .modal #unimport-modal {
                        div .modal-background onclick="closeUnimportModal()" {}
                        div .modal-card {
                            header .modal-card-head {
                                p .modal-card-title {
                                    span .icon.has-text-danger { i .fa-solid.fa-triangle-exclamation {} }
                                    " Annulation d'adhésion"
                                }
                                button .delete onclick="closeUnimportModal()" aria-label="close" {}
                            }
                            section .modal-card-body {
                                div #unimport-loading .has-text-centered {
                                    span .icon.is-large { i .fa-solid.fa-spinner.fa-spin {} }
                                }
                                div #unimport-content .is-hidden {
                                    div .notification.is-warning.is-light {
                                        p {
                                            strong { "Attention" }
                                            " — ceci va annuler l'adhésion pour la saison "
                                            strong #unimport-season {}
                                            "."
                                        }
                                        p .mt-2 {
                                            "Vous pourrez la ré-importer dans "
                                            a #unimport-reimport-link href="" {}
                                            "."
                                        }
                                    }
                                    div #unimport-warnings {}
                                }
                                div #unimport-error .notification.is-danger.is-hidden {}
                            }
                            footer .modal-card-foot {
                                form #unimport-form method="post" {
                                    button .button.is-danger type="submit" #unimport-confirm disabled {
                                        span .icon { i .fa-solid.fa-trash {} }
                                        span { "Confirmer l'annulation" }
                                    }
                                }
                                button .button onclick="closeUnimportModal()" { "Annuler" }
                            }
                        }
                    }
                }

                    // Delete confirmation modal (god only)
                    @if is_god && !is_self {
                        div .modal #delete-staff-modal {
                            div .modal-background onclick="closeDeleteStaffModal()" {}
                            div .modal-card {
                                header .modal-card-head {
                                    p .modal-card-title {
                                        span .icon.has-text-danger { i .fa-solid.fa-trash {} }
                                        " Supprimer ce membre"
                                    }
                                    button .delete onclick="closeDeleteStaffModal()" aria-label="close" {}
                                }
                                section .modal-card-body {
                                    div .notification.is-warning.is-light {
                                        p {
                                            strong { "Attention" }
                                            " — cette action est définitive et supprimera "
                                            strong { (staff.first_name) " " (staff.last_name) }
                                            " de la base de données."
                                        }
                                    }
                                    div #delete-staff-error .notification.is-danger.is-hidden {}
                                    div #delete-staff-loading .has-text-centered.is-hidden {
                                        span .icon.is-large { i .fa-solid.fa-spinner.fa-spin {} }
                                    }
                                }
                                footer .modal-card-foot {
                                    button .button.is-danger #delete-staff-confirm {
                                        span .icon { i .fa-solid.fa-trash {} }
                                        span { "Supprimer définitivement" }
                                    }
                                button .button onclick="closeDeleteStaffModal()" { "Annuler" }
                            }
                        }
                    }
                }
            }
        }
    };

    let extra_scripts = html! {
        @if can_manage_qualifs {
            script {
                (maud::PreEscaped(format!(r#"(function() {{
    const PREFIX = "{p}";
    const STAFF_ID = "{}";
    const CAN_MANAGE_STAFF = {};
    const CONFIRM_CHANGES = {};

    // Staff managers use the scoped management API; others use self-service.
    const addUrl = CAN_MANAGE_STAFF ? PREFIX + '/api/staff-qualif' : PREFIX + '/api/my/staff-qualif';
    const deleteUrl = function(id) {{
        return CAN_MANAGE_STAFF ? PREFIX + '/api/staff-qualif/' + id : PREFIX + '/api/my/staff-qualif/' + id;
    }};

    const addBtn = document.getElementById('add-pq-btn');
    if (addBtn) {{
        addBtn.addEventListener('click', async () => {{
            const qual = document.getElementById('pq-qual').value;
            const date = document.getElementById('pq-date').value;
            if (!qual || !date) {{ alert('Tous les champs sont requis'); return; }}
            if (CONFIRM_CHANGES && !confirm('Ajouter cette qualification à ce bénévole ?')) return;
            const res = await fetch(addUrl, {{
                method: 'POST',
                headers: {{ 'Content-Type': 'application/json' }},
                body: JSON.stringify({{ staff_id: STAFF_ID, qualification_id: parseInt(qual), obtained_date: date }})
            }});
            if (res.ok) {{ location.reload(); }}
            else {{ const e = await res.json(); alert(e.error || 'Erreur'); }}
        }});
    }}

    document.querySelectorAll('.pq-delete-btn').forEach(btn => {{
        btn.addEventListener('click', async () => {{
            if (!confirm('Supprimer cette qualification ?')) return;
            const res = await fetch(deleteUrl(btn.dataset.id), {{ method: 'DELETE' }});
            if (res.ok) {{ location.reload(); }}
            else {{ const e = await res.json(); alert(e.error || 'Erreur'); }}
        }});
    }});

    document.querySelectorAll('.pq-proof-upload').forEach(inp => {{
        inp.addEventListener('change', async () => {{
            const file = inp.files[0];
            if (!file) return;
            if (CONFIRM_CHANGES && !confirm('Modifier le justificatif de ce bénévole ?')) {{ inp.value = ''; return; }}
            const fd = new FormData();
            fd.append('proof', file);
            const res = await fetch(PREFIX + '/api/staff-qualif/' + inp.dataset.id + '/proof', {{
                method: 'POST', body: fd
            }});
            if (res.ok) {{ location.reload(); }}
            else {{ const e = await res.json(); alert(e.error || 'Erreur'); }}
        }});
    }});

    document.querySelectorAll('.pq-proof-delete-btn').forEach(btn => {{
        btn.addEventListener('click', async () => {{
            if (!confirm('Supprimer le justificatif ?')) return;
            const res = await fetch(PREFIX + '/api/staff-qualif/' + btn.dataset.id + '/proof', {{ method: 'DELETE' }});
            if (res.ok) {{ location.reload(); }}
            else {{ const e = await res.json(); alert(e.error || 'Erreur'); }}
        }});
    }});
}})();"#, staff.id, is_admin || manages_person, !is_self)))
            }
        }
        @if is_admin && !payment_history.is_empty() {
            script {
                (maud::PreEscaped(format!(r#"(function() {{
    const PREFIX = "{p}";
    const modal = document.getElementById('unimport-modal');
    const form = document.getElementById('unimport-form');
    const loading = document.getElementById('unimport-loading');
    const content = document.getElementById('unimport-content');
    const errorDiv = document.getElementById('unimport-error');
    const seasonSpan = document.getElementById('unimport-season');
    const reimportLink = document.getElementById('unimport-reimport-link');
    const warningsDiv = document.getElementById('unimport-warnings');
    const confirmBtn = document.getElementById('unimport-confirm');

    window.openUnimportModal = async function(btn) {{
        const paymentId = btn.dataset.paymentId;
        const staffId = btn.dataset.staffId;
        modal.classList.add('is-active');
        loading.classList.remove('is-hidden');
        content.classList.add('is-hidden');
        errorDiv.classList.add('is-hidden');
        confirmBtn.disabled = true;
        warningsDiv.innerHTML = '';

        form.action = PREFIX + '/api/person/' + staffId + '/unimport/' + paymentId;

        try {{
            const res = await fetch(PREFIX + '/api/person/' + staffId + '/unimport/' + paymentId);
            if (!res.ok) {{
                const e = await res.json();
                throw new Error(e.error || 'Erreur serveur');
            }}
            const data = await res.json();
            seasonSpan.textContent = data.season;

            if (data.is_helloasso) {{
                reimportLink.href = PREFIX + '/online';
                reimportLink.textContent = 'les adhésions en ligne';
            }} else {{
                reimportLink.href = PREFIX + '/cash';
                reimportLink.textContent = 'les paiements espèces/chèques';
            }}

            let warnings = [];
            if (data.presence_count > 0) {{
                warnings.push('<span class="icon has-text-warning"><i class="fa-solid fa-calendar-xmark"></i></span> ' +
                    data.presence_count + ' créneau(x) de planning resteront enregistrés pour ce bénévole.');
            }}
            if (data.role_count > 0) {{
                warnings.push('<span class="icon has-text-info"><i class="fa-solid fa-users"></i></span> ' +
                    data.role_count + ' inscription(s) à des pôles resteront enregistrées.');
            }}
            if (data.other_payment_count === 0) {{
                warnings.push('<span class="icon has-text-danger"><i class="fa-solid fa-user-slash"></i></span> ' +
                    'C\'est la dernière adhésion de ce bénévole — la fiche restera mais sans aucune cotisation.');
            }}
            if (warnings.length > 0) {{
                warningsDiv.innerHTML = '<div class="notification is-info is-light mt-3"><ul>' +
                    warnings.map(function(w) {{ return '<li class="mb-1">' + w + '</li>'; }}).join('') +
                    '</ul></div>';
            }}

            loading.classList.add('is-hidden');
            content.classList.remove('is-hidden');
            confirmBtn.disabled = false;
        }} catch (err) {{
            loading.classList.add('is-hidden');
            errorDiv.textContent = err.message;
            errorDiv.classList.remove('is-hidden');
        }}
    }};

    window.closeUnimportModal = function() {{
        modal.classList.remove('is-active');
    }};

    document.addEventListener('keydown', function(e) {{
        if (e.key === 'Escape') closeUnimportModal();
    }});
}})();"#)))
            }
        }
        @if is_god && !is_self {
            script {
                (maud::PreEscaped(format!(r#"(function() {{
    const PREFIX = "{}";
    const STAFF_ID = "{}";
    const modal = document.getElementById('delete-staff-modal');
    const errorDiv = document.getElementById('delete-staff-error');
    const loading = document.getElementById('delete-staff-loading');
    const confirmBtn = document.getElementById('delete-staff-confirm');

    window.openDeleteStaffModal = function() {{
        modal.classList.add('is-active');
        errorDiv.classList.add('is-hidden');
        loading.classList.add('is-hidden');
        confirmBtn.disabled = false;
    }};

    window.closeDeleteStaffModal = function() {{
        modal.classList.remove('is-active');
    }};

    confirmBtn.addEventListener('click', async () => {{
        confirmBtn.disabled = true;
        loading.classList.remove('is-hidden');
        errorDiv.classList.add('is-hidden');
        try {{
            const res = await fetch(PREFIX + '/api/person/' + STAFF_ID + '/delete', {{
                method: 'POST'
            }});
            const data = await res.json();
            if (res.ok) {{
                window.location.href = PREFIX + '/staff';
                return;
            }}
            let msg;
            if (res.status === 409 && Array.isArray(data.blockers)) {{
                msg = 'Ce membre ne peut pas être supprimé car il/elle :<ul class="mt-2">' +
                    data.blockers.map(function(b) {{ return '<li>' + b + '</li>'; }}).join('') +
                    '</ul>';
            }} else {{
                msg = data.error || 'Erreur serveur';
            }}
            errorDiv.innerHTML = msg;
            errorDiv.classList.remove('is-hidden');
            confirmBtn.disabled = false;
        }} catch (err) {{
            errorDiv.textContent = err.message || 'Erreur serveur';
            errorDiv.classList.remove('is-hidden');
            confirmBtn.disabled = false;
        }} finally {{
            loading.classList.add('is-hidden');
        }}
    }});

    const deleteBtn = document.getElementById('delete-staff-btn');
    if (deleteBtn) {{
        deleteBtn.addEventListener('click', openDeleteStaffModal);
    }}
}})();"#, p, staff.id)))
            }
        }
        @if is_self || is_god {
            script {
                (maud::PreEscaped(format!(r#"(function() {{
    const PREFIX = "{}";
    const STAFF_ID = "{}";

    document.querySelectorAll('.session-delete-btn').forEach(btn => {{
        btn.addEventListener('click', async () => {{
            if (!confirm('Déconnecter cet appareil ?')) return;
            btn.classList.add('is-loading');
            const res = await fetch(PREFIX + '/api/person/' + STAFF_ID + '/session/' + btn.dataset.sessionId, {{
                method: 'DELETE'
            }});
            if (res.ok) {{ location.reload(); }}
            else {{
                btn.classList.remove('is-loading');
                const e = await res.json();
                alert(e.error || 'Erreur');
            }}
        }});
    }});
}})();"#, p, staff.id)))
            }
        }
    };

    let title = format!("{} {} - PowPow", staff.first_name, staff.last_name);
    page(
        &title,
        p,
        &NavKind::Standard,
        "",
        extra_head,
        content,
        extra_scripts,
    )
}
