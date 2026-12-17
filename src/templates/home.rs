use super::{NavKind, PageMarkup, page_with_footer};
use crate::{
    models::{ContentMap, Equipment, EquipmentStatus, EquipmentType, NewsRow},
    webcam::Frame,
};
use chrono::Datelike;
use maud::{Markup, PreEscaped, html};

#[derive(Clone, Copy)]
pub struct HomeAccess {
    pub logged_in: bool,
    pub membership_required: bool,
}

#[allow(clippy::too_many_arguments)]
pub fn index(
    prefix: &str,
    equipments: &[Equipment],
    station_open: bool,
    photo_ids: &[(uuid::Uuid, String)],
    staff_photo_ids: &[(uuid::Uuid, String)],
    contents: &ContentMap,
    dicton: Option<&str>,
    news_items: &[NewsRow],
    access: HomeAccess,
    association_slug: &str,
    webcam: Option<&Frame>,
    plan_enabled: bool,
) -> Markup {
    let p = prefix;
    let HomeAccess {
        logged_in,
        membership_required,
    } = access;

    // Split equipments into slopes and ski tows
    let slopes: Vec<&Equipment> = equipments
        .iter()
        .filter(|e| e.kind == EquipmentType::SkiSlope)
        .collect();
    let tows: Vec<&Equipment> = equipments
        .iter()
        .filter(|e| e.kind == EquipmentType::SkiTow)
        .collect();

    let open_slopes = slopes
        .iter()
        .filter(|e| e.status == EquipmentStatus::Open)
        .count();
    let partial_slopes = slopes
        .iter()
        .filter(|e| e.status == EquipmentStatus::Partial)
        .count();
    let total_slopes = slopes.len();
    let open_tows = tows
        .iter()
        .filter(|e| e.status == EquipmentStatus::Open)
        .count();
    let partial_tows = tows
        .iter()
        .filter(|e| e.status == EquipmentStatus::Partial)
        .count();
    let total_tows = tows.len();

    // Build JSON array of photo objects for the hero slideshow
    let photo_ids_json = serde_json::to_string(
        &photo_ids
            .iter()
            .map(|(id, name)| serde_json::json!({"id": id, "name": name}))
            .collect::<Vec<_>>(),
    )
    .unwrap_or_else(|_| "[]".to_string());

    let extra_head = html! {};

    let content = html! {
        @if membership_required {
            section .section.py-4 {
                div .container { (super::membership_notice(association_slug, false)) }
            }
        }
        // ── Hero section ─────────────────────────────────────────────
        section #hero .hero-station {
            div .hero-slides data-prefix=(p) data-photos=(photo_ids_json) {}
            div .hero-overlay {
                div .hero-overlay-content {
                    @let block = contents.get("hero-subtitle");
                    @if let Some(img_id) = block.image_id {
                        img .hero-logo
                            src=(format!("{p}/content-images/{img_id}"))
                            alt="Logo Station";
                    }
                    h1 .hero-title { (block.title) }
                    @let body_html = block.render_body(p);
                    @if !body_html.is_empty() {
                        div .hero-subtitle { (PreEscaped(body_html)) }
                    }
                    div .hero-buttons {
                        @if let (Some(url), Some(label)) = (block.link_url.as_ref(), block.link_label.as_ref())  {
                            a .btn-station.btn-station-call-to-action
                            href=(url)
                            target="_blank" {
                                (label)
                            }
                        }
                        @for (slug, anchor, css_class) in [
                            ("infos-station", "infosplus", "btn-station-info"),
                            ("pricing", "pricing", "btn-station-events"),
                            ("ski-renting", "ski-renting", "btn-station-rental"),
                            ("driving-indications", "driving-indications", "btn-station-directions"),
                            ("about-association", "about-association", "btn-station-about-association"),
                        ] {
                            @let block = contents.get(slug);
                            @if !block.title.is_empty() {
                                a class=(format!("btn-station {css_class}"))
                                  href=(format!("#{anchor}")) {
                                    (block.title)
                                }
                            }
                        }
                    }
                }
            }
        }

        // ── Infos Station ────────────────────────────────────────────
        section #infosplus .section.section-info {
            div .container {
                div .columns.is-multiline {
                    // Column 1: Station status
                    div .column.is-4 {
                        h2 .section-heading.has-text-white { "LA STATION EST :" }
                        @if station_open {
                            div .station-status-badge.is-open {
                                span .icon.is-large { i .fa-solid.fa-circle-check.fa-2x {} }
                                span { "OUVERTE" }
                            }
                        } @else {
                            div .station-status-badge.is-closed {
                                span .icon.is-large { i .fa-solid.fa-circle-xmark.fa-2x {} }
                                span { "FERMÉE" }
                            }
                        }
                        p .has-text-white.mt-3.is-size-7 {
                            "Pistes : " (open_slopes) "/" (total_slopes) " ouvertes"
                            @if partial_slopes > 0 {
                                " (" (partial_slopes) " partielles)"
                            }
                            br;
                            "Téléskis : " (open_tows) "/" (total_tows) " ouverts"
                            @if partial_tows > 0 {
                                " (" (partial_tows) " partiels)"
                            }
                        }
                        // Editable infos-station block (below status)
                        @let block = contents.get("infos-station");
                        @let body_html = block.render_body(p);
                        @if !body_html.is_empty() {
                            div .content.has-text-white.mt-4 {
                                (PreEscaped(body_html))
                            }
                        }
                    }

                    // Column 2: Pistes with progress bars
                    div .column.is-4 {
                        h2 .section-heading.has-text-white { "Pistes" }
                        @for slope in &slopes {
                            div .equip-row {
                                @if let Some(diff) = slope.difficulty {
                                    span .difficulty-dot style=(format!("background:{}", diff.css_color())) {}
                                }
                                span .equip-name { (slope.name) }
                                div .equip-bar {
                                    div class=(format!("equip-bar-fill {}", slope.status.css_class()))
                                        data-progress="100" style="width:0%" {}
                                }
                                span .equip-status { (slope.status.label_piste()) }
                            }
                        }
                        // Legend
                        div .equip-legend.mt-4 {
                            span .equip-legend-item {
                                span .equip-legend-dot.is-open {}
                                "Ouvert"
                            }
                            span .equip-legend-item {
                                span .equip-legend-dot.is-partial {}
                                "Partiellement ouvert"
                            }
                            span .equip-legend-item {
                                span .equip-legend-dot.is-closed {}
                                "Fermé"
                            }
                        }
                        a #home-webcam .is-block.mt-4 href={(p) "/webcam"}
                          data-image=(webcam.map_or("", |frame| frame.filename.as_str())) {
                            figure .webcam-view {
                                img .station-preview-image .is-hidden[webcam.is_none()]
                                  src=[webcam.map(|frame| format!("{p}/webcam/images/{}", frame.thumbnail()))]
                                  alt="Dernière image de la webcam" loading="lazy" decoding="async";
                                div .home-webcam-placeholder .is-hidden[webcam.is_some()] {
                                    "Aucune image disponible."
                                }
                                figcaption .webcam-caption {
                                    strong {
                                        span .icon.mr-1 { i .fa-solid.fa-camera {} }
                                        "Webcam"
                                    }
                                }
                            }
                        }
                        // Dicton du jour
                        @if let Some(dicton_text) = dicton {
                            div .dicton-du-jour.mt-4 {
                                h3 .dicton-title {
                                    span .icon.mr-1 { i .fa-solid.fa-feather-pointed {} }
                                    "Dicton du jour"
                                }
                                div .dicton-text { (PreEscaped(dicton_text)) }
                            }
                        }
                    }

                    // Column 3: Téléskis + trail map
                    div .column.is-4 {
                        h2 .section-heading.has-text-white { "Téléskis" }
                        @for tow in &tows {
                            div .equip-row {
                                span .equip-name { (tow.name) }
                                div .equip-bar {
                                    div class=(format!("equip-bar-fill {}", tow.status.css_class()))
                                        data-progress="100" style="width:0%" {}
                                }
                                span .equip-status { (tow.status.label_tow()) }
                            }
                        }
                        // Mini-plan coloré selon l'ouverture ; le plan 3D ne se charge qu'à la demande.
                        @let trail = contents.get("trail-map");
                        div #home-trail-map .trail-map.mt-4 {
                            @if plan_enabled {
                                a .trail-map-link href={(p) "/plan/"}
                                  aria-label="Ouvrir le plan 3D interactif" {
                                    (crate::trail_map::render(equipments, p))
                                }
                            } @else {
                                (crate::trail_map::render(equipments, p))
                            }
                            div .trail-map-actions {
                                @if plan_enabled {
                                    a .btn-station.btn-station-plan href={(p) "/plan/"} {
                                        span .icon.mr-1 { i .fa-solid.fa-cube {} }
                                        "Tester les pistes en 3D"
                                    }
                                }
                                @if let Some(img_id) = trail.image_id {
                                    a .img-modal-trigger.trail-map-illustrated href="#"
                                      data-src={(p) "/content-images/" (img_id)} {
                                        span .icon.mr-1 { i .fa-solid.fa-image {} }
                                        "Plan illustré"
                                    }
                                }
                            }
                        }
                        @if let Some(url) = trail.link_url.as_ref() {
                            div .mt-3 {
                                a .btn-station.btn-station-call-to-action
                                  href=(url)
                                  target="_blank" {
                                    "Vente en ligne"
                                }
                            }
                        }
                    }
                }
            }
        }

        // ── About / Description ──────────────────────────────────────
        section #about-association .section.section-navbar {
            div .container {
                div .columns {
                    div .column.is-7 {
                        @let block = contents.get("about-station");
                        h2 .section-heading.has-text-white { (block.title) }
                        div .content.has-text-white {
                            (PreEscaped(block.render_body(p)))
                        }
                        @if let Some(img_id) = block.image_id {
                            img src=(format!("{p}/content-images/{img_id}"))
                                alt=(block.title)
                                style="max-width:100%;border-radius:6px;";
                        }
                        @if let Some(ref url) = block.link_url {
                            @let label = block.link_label.as_deref().unwrap_or(url);
                            div .has-text-centered {
                                a .btn-station.btn-station-call-to-action href=(url) target="_blank" {
                                    (label)
                                }
                            }
                        }
                    }
                    div .column.is-5 {
                        div .section-about-association {
                            @let block = contents.get("about-association");
                            h3 .title.is-4.has-text-centered { (block.title) }
                            div .content {
                                (PreEscaped(block.render_body(p)))
                            }
                            @if let Some(img_id) = block.image_id {
                                img src=(format!("{p}/content-images/{img_id}"))
                                    alt=(block.title)
                                    style="max-width:100%;border-radius:6px;";
                            }
                            @if let Some(ref url) = block.link_url {
                                @let label = block.link_label.as_deref().unwrap_or(url);
                                div .has-text-centered {
                                    a .btn-station.btn-station-call-to-action href=(url) target="_blank" {
                                        (label)
                                    }
                                }
                            }
                            @if !staff_photo_ids.is_empty() {
                                @let staff_ids_json = serde_json::to_string(
                                    &staff_photo_ids
                                        .iter()
                                        .map(|(id, name)| serde_json::json!({"id": id, "name": name}))
                                        .collect::<Vec<_>>(),
                                ).unwrap_or_else(|_| "[]".to_string());
                                div .staff-carousel data-prefix=(p) data-photos=(staff_ids_json) {
                                    div .staff-carousel-track {}
                                    button .staff-carousel-btn.staff-prev type="button" { "❮" }
                                    button .staff-carousel-btn.staff-next type="button" { "❯" }
                                }
                            }
                        }
                    }
                }
            }
        }

        // ── Actualités (RSS) ───────────────────────────────────────────
        @if !news_items.is_empty() {
            section .section.section-navbar {
                div .container {
                    h2 .section-heading.has-text-centered.has-text-white {
                        "Actualités "
                    }
                    h3 .has-text-centered {
                        a href=(news_items[0].link) target="_blank" rel="noopener" {
                            (news_items[0].text)
                            @if news_items[0].has_image {
                                img src=(format!("{p}/news-images/{}", news_items[0].id))
                                    width="16"
                                    height="16"
                                    alt="" loading="lazy";
                            }
                        }
                    }
                    div .news-grid {
                        @for item in &news_items[1..] {
                            a .news-card href=(item.link) target="_blank" rel="noopener" {
                                @if item.has_image {
                                    img .news-card-img
                                        src=(format!("{p}/news-images/{}", item.id))
                                        alt="" loading="lazy";
                                }
                                @if let Some(dt) = item.pub_date {
                                    span .news-date {
                                        (format_date_fr_short(dt))
                                    }
                                }
                                p .news-text { (item.text) }
                            }
                        }
                    }
                }
            }
        }

        // ── Accès / Driving indications (olive) ─────────────────────
        section #driving-indications .section.section-directions {
            div .container {
                @let block = contents.get("driving-indications");
                h2 .section-heading.has-text-centered.has-text-white { (block.title) }
                div .columns.is-centered {
                    div .column.is-8 {
                        @if let Some(img_id) = block.image_id {
                            div .has-text-centered.mb-4 {
                                img src=(format!("{p}/content-images/{img_id}"))
                                    alt=(block.title)
                                    style="max-width:100%;border-radius:6px;";
                            }
                        }
                        div .content.has-text-white {
                            (PreEscaped(block.render_body(p)))
                        }
                        @if let Some(ref url) = block.link_url {
                            @let label = block.link_label.as_deref().unwrap_or(url);
                            div .has-text-centered.mt-4 {
                                a .btn-station.btn-station-call-to-action href=(url) target="_blank" {
                                    (label)
                                }
                            }
                        }
                    }
                }
            }
        }

        // ── Tarifs (pricing) ─────────────────────────────────────────
        section #pricing .section.section-events {
            div .container {
                @let block = contents.get("pricing");
                h2 .section-heading.has-text-centered.has-text-white { (block.title) }
                div .columns.is-centered {
                    div .column.is-8 {
                        div .content.has-text-white {
                            (PreEscaped(block.render_body(p)))
                        }
                        @if let Some(img_id) = block.image_id {
                            div .has-text-centered.mb-4 {
                                img src=(format!("{p}/content-images/{img_id}"))
                                    alt=(block.title)
                                    style="max-width:100%;border-radius:6px;";
                            }
                        }
                        @if let Some(ref url) = block.link_url {
                            @let label = block.link_label.as_deref().unwrap_or(url);
                            div .has-text-centered.mt-4 {
                                a .btn-station.btn-station-call-to-action href=(url) target="_blank" {
                                    (label)
                                }
                            }
                        }
                    }
                }
            }
        }

        // ── Événements ───────────────────────────────────────────────
        section .section.section-info {
            div .container {
                @let block = contents.get("events");
                h2 .section-heading.has-text-centered.has-text-white { (block.title) }
                div .columns.is-centered {
                    div .column.is-8 {
                        div .box {
                            div .content {
                                (PreEscaped(block.render_body(p)))
                            }
                            @if let Some(img_id) = block.image_id {
                                img src=(format!("{p}/content-images/{img_id}"))
                                    alt=(block.title)
                                    style="max-width:100%;border-radius:6px;";
                            }
                            @if let Some(ref url) = block.link_url {
                                @let label = block.link_label.as_deref().unwrap_or(url);
                                a .btn-station.btn-station-call-to-action href=(url) target="_blank" {
                                    (label)
                                }
                            }
                        }
                    }
                }
            }
        }

        // ── Salle hors-sac + Newsletter ──────────────────────────────
        section #ski-renting .section.section-rental {
            div .container {
                div .columns {
                    div .column.is-6 {
                        @let block = contents.get("salle-hors-sac");
                        h2 .section-heading.has-text-white { (block.title) }
                        div .content.has-text-white {
                            (PreEscaped(block.render_body(p)))
                        }
                        @if let Some(img_id) = block.image_id {
                            img src=(format!("{p}/content-images/{img_id}"))
                                alt=(block.title)
                                style="max-width:100%;border-radius:6px;";
                        }
                        @if let Some(ref url) = block.link_url {
                            @let label = block.link_label.as_deref().unwrap_or(url);
                            a .btn-station.btn-station-call-to-action href=(url) target="_blank" {
                                (label)
                            }
                        }
                    }
                    div .column.is-6 {
                        @let block = contents.get("ski-renting");
                        h2 .section-heading.has-text-white { (block.title) }
                        div .content.has-text-white {
                            (PreEscaped(block.render_body(p)))
                        }
                        @if let Some(img_id) = block.image_id {
                            img src=(format!("{p}/content-images/{img_id}"))
                                alt=(block.title)
                                style="max-width:100%;border-radius:6px;";
                        }
                        @if let Some(ref url) = block.link_url {
                            @let label = block.link_label.as_deref().unwrap_or(url);
                            a .btn-station.btn-station-call-to-action href=(url) target="_blank" {
                                (label)
                            }
                        }
                    }
                }
            }
        }

        // ── Fullscreen image modal ────────────────────────────────────
        div #img-modal .img-modal {
            button .img-modal-close type="button" aria-label="Fermer" { "\u{2715}" }
            img .img-modal-content src="" alt="";
        }
    };

    let nav_kind = if logged_in {
        NavKind::Standard
    } else {
        NavKind::LoginOnly
    };

    page_with_footer(
        None,
        prefix,
        &nav_kind,
        "",
        &PageMarkup {
            head: extra_head,
            body: content,
            scripts: html! {},
        },
        Some(contents),
    )
}

/// Format a `DateTime<Utc>` as a short French date (e.g. "15 janvier 2026").
fn format_date_fr_short(dt: chrono::DateTime<chrono::Utc>) -> String {
    let d = dt.date_naive();
    let month = match d.month() {
        1 => "janvier",
        2 => "février",
        3 => "mars",
        4 => "avril",
        5 => "mai",
        6 => "juin",
        7 => "juillet",
        8 => "août",
        9 => "septembre",
        10 => "octobre",
        11 => "novembre",
        12 => "décembre",
        _ => "???",
    };
    format!("{} {} {}", d.day(), month, d.year())
}
