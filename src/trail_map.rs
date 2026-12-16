//! Mini-plan des pistes de la page d'accueil.
//!
//! Les tracés sont projetés depuis le plan 3D (`/plan/`), dans sa vue d'ouverture,
//! pour que l'on reconnaisse la station en passant de l'un à l'autre. Chaque piste et
//! chaque téléski porte un point coloré selon son état dans la table `equipments`.
//! Le fond est une capture du terrain 3D dans la même vue (`static/trail-map.webp`),
//! chargée en différé : les tracés et les points s'affichent tout de suite sans elle.
//! Le moteur `static/trail-3d.js`, chargé quand le plan approche de l'écran, drape
//! cette image sur le relief et fait légèrement tourner la vue au défilement ; il
//! déplace alors les éléments du SVG (repérés par `data-i`) pour qu'ils suivent.

use maud::{Markup, html};
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

use crate::models::{Equipment, EquipmentStatus, EquipmentType, PisteDifficulty};

// BEGIN GENERATED GEOMETRY (tools/trail-map/gen_rust.py)
const WIDTH: u32 = 640;
const HEIGHT: u32 = 542;
const TOP: (f32, f32) = (28.0, 72.1);
const FRONT: (f32, f32) = (550.6, 452.0);
const TOP_LABEL: &str = "SOMMET DU SAUZET · 1322 m";
const FRONT_LABEL: &str = "FRONT DE NEIGE · 975 m";

struct Item {
    /// Rang commun au SVG et au moteur 3D (`static/trail-3d.js`).
    index: usize,
    kind: EquipmentType,
    name: &'static str,
    d: &'static str,
    /// Position du point d'état : milieu de la piste, bas du téléski.
    dot: (f32, f32),
    /// Étiquette du téléski.
    tag: Option<(f32, f32)>,
}

#[rustfmt::skip]
const ITEMS: &[Item] = &[
    Item {
        index: 0,
        kind: EquipmentType::SkiSlope,
        name: "École",
        d: "M488 321L490 324L493 326L495 329L498 331L499 334L501 337L503 340L504 343L506 346L508 349L509 352L511 355L513 358L515 361L516 364L518 367L520 370L522 373L524 376L525 379L527 382L529 385L531 388L533 391L534 394L536 397L538 401L540 404L541 407L543 410L545 413L547 417L548 420L550 423L551 426L553 430L553 433L553 436L553 439L552 442L551 445L549 448L548 451L547 454",
        dot: (528.8, 384.9),
        tag: None,
    },
    Item {
        index: 1,
        kind: EquipmentType::SkiSlope,
        name: "Pierre Dorée",
        d: "M528 349L530 348L532 346L535 345L537 344L540 343L543 343L546 344L549 344L552 344L556 345L559 346L562 347L566 348L569 349L572 350L575 351L579 352L582 354L585 355L588 357L591 359L594 361L597 363L600 365L603 367L605 370L607 372L610 375",
        dot: (571.8, 350.1),
        tag: None,
    },
    Item {
        index: 2,
        kind: EquipmentType::SkiSlope,
        name: "Bois Bossu",
        d: "M359 283L360 280L361 277L362 274L363 273L365 271L367 270L369 268L372 268L374 267L377 266L380 265L383 264L386 265L389 265L392 265L395 265L399 265L402 266L405 266L408 267L412 267L415 267L418 268L421 268L424 269L428 269L431 270L434 271L437 272L440 273L444 274L447 275L450 277L453 278L456 280L459 282L461 284L464 286L467 288L469 290L472 292L474 295L475 298L476 300L477 303L478 306L479 309L480 312L480 315L481 318L481 322L482 325L482 328L483 331L483 334L484 337L484 340L485 343L485 346",
        dot: (441.5, 273.4),
        tag: None,
    },
    Item {
        index: 3,
        kind: EquipmentType::SkiSlope,
        name: "Les Gélinottes",
        d: "M199 233L202 231L205 230L208 228L210 226L213 225L216 223L219 222L223 222L226 222L229 222L233 222L236 223L239 224L243 226L246 227L249 229L253 231L256 232L259 233L263 234L265 234L267 233L268 232L268 230L268 227L267 225L267 223L266 220L266 218L265 216L264 213L264 211L263 209L262 207L262 205L261 203L261 200L261 198L262 196L263 194L265 192L266 190L267 188L269 186L271 185L272 183L274 181L276 180L279 179L281 178L284 177L287 177L290 178L294 178L297 179L300 180L303 181L306 182L309 183L313 184L316 185L319 187L322 188L325 189L328 190L331 192L334 193L337 194L341 195L344 196L347 197L350 198L353 199L356 200L359 201L363 202L366 203L369 203L372 204L375 205L378 205L382 206L385 207L388 208L391 209L394 210L397 211L400 212L403 213L406 214L410 215L413 216L416 217L419 219L422 220L424 222L427 224L430 225L432 227L435 230L437 232L439 234L441 236L443 239L445 241L446 244L447 246L449 249L450 252L452 254L453 257L455 260L456 262L457 265L459 268L460 270L462 273L464 276L465 279L467 282L468 284L470 287L472 290L473 293L475 295L477 298L479 301L480 304L482 306L484 309L486 312L488 314L489 317L491 320L493 323L495 326L497 329L498 332L500 335L502 338L503 341L505 344L507 347L508 350L510 353L512 356L513 359L515 362L517 365L519 368L520 371L522 374L524 377L526 380L528 383L529 386L531 389L533 392L535 395L537 398L538 402L540 405L542 408L544 411L546 414L547 418L549 421L550 424L552 428L553 431L553 434L553 437L553 440L551 443L550 446L549 449L547 452L547 454",
        dot: (416.3, 217.6),
        tag: None,
    },
    Item {
        index: 4,
        kind: EquipmentType::SkiSlope,
        name: "Le S",
        d: "M199 233L197 235L196 238L195 241L194 244L194 247L194 251L195 254L196 257L197 261L199 264L201 267L203 270L205 273L207 276L209 278L212 281L214 283L217 286L220 287L223 289L227 290L230 291L234 291L238 292L241 292L245 292L249 292L252 292L256 293L259 293L262 295L266 297L269 299L272 301L275 303L278 305L281 307L283 309L286 312L288 315L290 318L292 321L293 324L295 327L295 330L296 334L297 337L298 341L299 344L300 348L301 351L302 355L304 358L305 361L307 365L308 368L310 371L311 374L313 378L314 381L316 385L317 388L319 392L320 396L322 399L324 403L325 406L327 409L329 412L330 416L332 419L334 422L336 426L337 429L339 433L341 436L343 440L345 443L347 447L348 450L350 454L352 457L354 461L357 464L359 468L362 471L365 473L368 476L372 478L376 479L379 480L383 480L387 479L390 478L394 477L397 476L400 475L403 474L406 472L408 471L411 469L413 467L416 465L418 463L420 461L423 459L425 457L427 454L429 452L430 449L432 447L434 445L436 443L437 441L440 440L442 438L445 438L448 437L452 437L455 437L458 437L462 437L465 438L469 439L472 441L476 442L479 443L483 445L486 447L490 448L493 450L496 452L500 454L503 455L507 456L510 456L514 456L518 456",
        dot: (327.9, 411.2),
        tag: None,
    },
    Item {
        index: 5,
        kind: EquipmentType::SkiSlope,
        name: "Le Goulet",
        d: "M318 390L322 392L326 394L329 395L333 397L337 398L340 400L344 401L348 403L351 404L355 406L359 407L362 408L366 410L370 411L374 412L377 413L381 414L385 415L388 416L392 417L396 418L399 420L403 421L407 422L410 424L414 425L418 426L421 428L425 429L428 430L432 431L436 433L439 434L443 435L446 436L449 436L453 436L456 437L459 437L463 438L466 439L470 440L473 441L477 442L481 444L484 445L487 447L491 449L494 451L498 453L501 454L505 455L508 456L512 456L515 456L518 456",
        dot: (417.4, 426.3),
        tag: None,
    },
    Item {
        index: 6,
        kind: EquipmentType::SkiSlope,
        name: "La Rouge",
        d: "M279 252L281 255L283 258L284 260L286 263L288 266L290 269L291 273L293 276L295 279L297 282L299 285L301 288L303 291L306 294L308 296L311 298L314 301L317 302L320 304L324 305L327 307L331 308L334 309L338 309L342 310L345 311L348 311L352 312L355 313L359 314L362 315L366 316L369 317L373 319L376 320L380 322L383 324L386 326L389 328L392 330L395 332L398 335L401 337L405 339L408 341L411 343L414 345L417 348L420 350L422 353L425 356L428 358L430 361L433 364L436 366L439 369L441 372L444 375L446 378L449 381L452 383L454 386L457 389L459 392L462 395L464 398L467 401L469 404L472 406L474 409L477 412L480 415L482 418L485 421L487 424L490 426L493 429L495 432L498 435L501 438L503 441L506 444L508 446L511 449L514 452L517 455L518 456",
        dot: (405.7, 339.7),
        tag: None,
    },
    Item {
        index: 7,
        kind: EquipmentType::SkiSlope,
        name: "La Combe",
        d: "M28 71L28 69L29 68L30 67L32 66L35 66L39 67L42 69L45 70L48 72L50 75L52 77L55 79L57 82L60 84L63 86L65 88L68 90L71 92L74 94L77 96L80 98L83 100L87 102L90 104L93 106L96 108L99 110L103 111L106 113L109 115L112 117L116 119L119 121L123 122L126 123L130 124L133 125L136 126L140 127L143 129L147 130L150 131L154 133L157 134L161 136L164 137L167 138L171 140L174 142L177 143L180 145L183 147L186 149L189 151L192 153L195 155L198 157L201 159L204 161L207 163L210 165L213 166L216 168L219 170L222 172L226 173L229 175L232 177L235 179L238 180L241 182L244 184L247 185L250 187L253 189L256 191L259 193L262 194L265 196L269 198L272 199L275 201L278 203L281 204L284 206L287 208L290 209L293 211L296 213L299 214L302 216L306 217L309 219L312 221L315 223L318 224L321 226L324 228L327 229L330 231L333 232L336 234L340 235L343 236L346 238L349 240L352 241L355 243L358 244L361 246L364 248L367 249L369 251L371 254L372 257L374 259L374 260",
        dot: (201.0, 158.6),
        tag: None,
    },
    Item {
        index: 8,
        kind: EquipmentType::SkiSlope,
        name: "Pierre Aigue",
        d: "M28 71L26 73L24 75L24 78L25 80L26 83L27 86L29 88L31 90L33 93L35 95L37 98L40 100L42 102L44 104L47 106L49 109L52 111L54 113L56 115L59 117L61 119L63 121L66 122L68 124L70 125L73 127L75 130L78 132L81 134L83 136L86 138L89 141L92 143L95 146L98 148L101 150L104 153L108 155L111 157L114 159L118 160L121 162L125 164L128 166L132 168L135 170L139 172L142 173L146 175L149 176L153 178L156 179L160 181L163 182L166 184L170 186L173 188L177 190L180 191L184 193L187 195L190 197L193 199L197 201L200 203L203 205L206 207L210 209L213 211L216 213L219 215L223 217L226 218L229 220L232 222L235 223L238 225L241 227L244 229L247 231L250 233L253 235L256 237L259 239L262 241L266 243L269 245L272 247L275 249L278 251L282 252L285 254L289 255L292 257L296 258L299 259L302 260L306 260L309 260L313 261L316 261L319 262L323 262L326 262L329 262L333 263L336 263L340 264L343 264L346 265L349 265L353 266L356 266L359 266L362 266L365 265L367 265L370 264L372 262L373 261L374 260",
        dot: (184.5, 193.8),
        tag: None,
    },
    Item {
        index: 9,
        kind: EquipmentType::SkiSlope,
        name: "L’Enversin",
        d: "M28 71L26 73L24 75L24 78L25 80L26 83L27 86L29 88L31 90L33 93L35 95L37 98L40 100L42 102L44 104L47 106L49 109L52 111L54 113L56 115L59 117L61 119L63 121L66 122L68 124L70 125L73 127L75 130L78 132L81 134L83 136L86 138L89 141L92 143L95 146L98 148L101 150L104 153L107 156L109 158L111 161L113 165L114 168L115 171L115 174L115 177L114 180L113 184L113 187L113 190L113 194L114 198L114 201L116 204L118 207L120 210L123 212L127 214L130 216L134 217L137 219L141 220L144 221L148 223L152 224L155 225L158 227L162 229L165 231L168 233L172 235L175 237L178 239L181 241L184 244L187 247L189 249L191 252L194 255L196 258L198 262L199 265L201 268L203 271L205 274L208 276L210 279L212 282L215 284L218 286L221 288L224 289L228 290L231 291L235 291L239 292L243 292L246 292L250 292L253 292L257 293L260 294L263 295L267 297L270 299L273 301L276 303L279 305L281 308L284 310L286 313L289 316L291 318L292 322L294 325L295 328L296 331L297 335L297 338L298 342L299 345L300 349L301 352L303 356L304 359L306 362L307 366L309 369L310 372L312 376L313 379L315 382L316 386L318 390L319 393L321 397L323 400L324 404L326 407L327 410L329 414L331 417L333 420L334 423L336 427L338 430L340 434L342 437L344 441L345 444L347 448L349 452L351 455L353 458L355 462L357 465L360 469L363 472L366 474L369 476L373 478L377 479L381 480L384 480L388 479L391 478L395 477L398 476L401 475L404 473L406 472L409 470L411 468L414 466L416 464L419 462L421 461L423 458L425 456L427 454L429 451L431 449L433 446L434 444L436 442L438 440L441 439L443 438L446 437L450 437L453 437L456 437L459 437L463 438L466 439L470 440L473 441L477 442L480 444L484 445L487 447L491 449L494 451L498 453L501 454L505 455L508 456L512 456L515 456L518 456",
        dot: (274.9, 302.6),
        tag: None,
    },
    Item {
        index: 10,
        kind: EquipmentType::SkiTow,
        name: "École",
        d: "M547 453L488 321",
        dot: (538.5, 434.6),
        tag: Some((480.3, 393.6)),
    },
    Item {
        index: 11,
        kind: EquipmentType::SkiTow,
        name: "Pierre Dorée",
        d: "M610 375L528 349",
        dot: (598.6, 370.9),
        tag: Some((573.5, 310.8)),
    },
    Item {
        index: 12,
        kind: EquipmentType::SkiTow,
        name: "Bois Bossu",
        d: "M485 346L359 282",
        dot: (467.6, 336.7),
        tag: Some((418.4, 296.9)),
    },
    Item {
        index: 13,
        kind: EquipmentType::SkiTow,
        name: "Ruches",
        d: "M518 455L199 233",
        dot: (473.1, 424.2),
        tag: Some((352.5, 323.0)),
    },
    Item {
        index: 14,
        kind: EquipmentType::SkiTow,
        name: "Sauzet",
        d: "M374 259L80 126L28 71",
        dot: (323.0, 236.4),
        tag: Some((272.1, 192.4)),
    },
];
const BACKGROUND_STYLE: &str = "width:132.000%;height:128.000%;left:-16.000%;top:-14.000%";
// END GENERATED GEOMETRY

/// Rapproche les noms du plan et de la base : « École » = « Ecole », « Pierre dorée » = « Pierre Dorée ».
fn key(name: &str) -> String {
    name.nfd()
        .filter(|c| !is_combining_mark(*c))
        .map(|c| {
            if matches!(c, '\'' | '\u{2019}') {
                ' '
            } else {
                c
            }
        })
        .collect::<String>()
        .to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn equipment_for<'a>(equipments: &'a [Equipment], item: &Item) -> Option<&'a Equipment> {
    let wanted = key(item.name);
    equipments
        .iter()
        .find(|e| e.kind == item.kind && key(&e.name) == wanted)
}

fn tag(x: f32, y: f32, text: &str, class: &str, index: &str) -> Markup {
    // Largeur approchée : environ 9,6 px par caractère en 17 px gras.
    #[allow(clippy::cast_precision_loss)]
    let width = text.chars().count() as f32 * 9.6 + 20.0;
    html! {
        g class=(class) data-i=(index) {
            rect x=(format!("{:.0}", x - width / 2.0)) y=(format!("{:.0}", y - 14.0))
                width=(format!("{width:.0}")) height="28" rx="6" {}
            text x=(format!("{x:.0}")) y=(format!("{:.0}", y + 6.0)) text-anchor="middle" { (text) }
        }
    }
}

/// Fond du mini-plan, servi sous `/static/trail-map.webp`.
pub const BACKGROUND: &[u8] = include_bytes!("../static/trail-map.webp");
/// Moteur 3D du mini-plan et ses données (relief, caméra, tracés), sous `/static/trail-3d.js`.
pub const SCRIPT_3D: &str = include_str!("../static/trail-3d.js");

/// Le mini-plan, coloré selon l'état courant des équipements.
pub fn render(equipments: &[Equipment], prefix: &str) -> Markup {
    let open = ITEMS
        .iter()
        .filter(|i| i.kind == EquipmentType::SkiSlope)
        .filter(|i| equipment_for(equipments, i).is_some_and(|e| e.status == EquipmentStatus::Open))
        .count();
    let label = format!(
        "Plan des pistes de Saint-Hilaire : {open} piste{} ouverte{}",
        if open > 1 { "s" } else { "" },
        if open > 1 { "s" } else { "" }
    );
    html! {
        div .trail-map-frame data-three={(prefix) "/static/trail-3d.js?v=" (env!("CARGO_PKG_VERSION"))} {
        img .trail-map-bg src={(prefix) "/static/trail-map.webp?v=" (env!("CARGO_PKG_VERSION"))} alt="" loading="lazy" decoding="async"
            style=(BACKGROUND_STYLE);
        svg .trail-map-svg viewBox=(format!("0 0 {WIDTH} {HEIGHT}")) role="img" aria-label=(label)
            xmlns="http://www.w3.org/2000/svg" {
            rect .tm-veil width=(WIDTH) height=(HEIGHT) {}
            @for item in ITEMS.iter().filter(|i| i.kind == EquipmentType::SkiSlope) {
                path .tm-run.tm-halo data-i=(item.index) d=(item.d) {}
            }
            @for item in ITEMS.iter().filter(|i| i.kind == EquipmentType::SkiSlope) {
                @let color = equipment_for(equipments, item)
                    .and_then(|e| e.difficulty).map_or("#65727b", PisteDifficulty::css_color);
                path .tm-run stroke=(color) data-i=(item.index) d=(item.d) { title { (item.name) } }
            }
            @for item in ITEMS.iter().filter(|i| i.kind == EquipmentType::SkiTow) {
                path .tm-lift-halo data-i=(item.index) d=(item.d) {}
                path .tm-lift data-i=(item.index) d=(item.d) { title { "Téléski " (item.name) } }
            }
            @for item in ITEMS {
                @if let Some((x, y)) = item.tag {
                    (tag(x, y, item.name, "tm-tag tm-lift-tag", &item.index.to_string()))
                }
            }
            @for item in ITEMS {
                @if let Some(equipment) = equipment_for(equipments, item) {
                    @let status = equipment.status;
                    @let slope = item.kind == EquipmentType::SkiSlope;
                    circle class=(format!("tm-dot {}{}", status.css_class(), if slope { "" } else { " tm-dot-lift" }))
                        data-i=(item.index) cx=(item.dot.0) cy=(item.dot.1) r=(if slope { "7" } else { "6" }) {
                        title {
                            @if slope { (item.name) " · " (status.label_piste()) }
                            @else { "Téléski " (item.name) " · " (status.label_tow()) }
                        }
                    }
                }
            }
            (tag(TOP.0 + 128.0, TOP.1 - 34.0, TOP_LABEL, "tm-tag", "top"))
            (tag(FRONT.0 - 30.0, FRONT.1 + 40.0, FRONT_LABEL, "tm-tag", "front"))
        }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn equipment(name: &str, kind: EquipmentType, status: EquipmentStatus) -> Equipment {
        Equipment {
            id: uuid::Uuid::new_v4(),
            name: name.into(),
            kind,
            status,
            difficulty: None,
        }
    }

    #[test]
    fn names_match_without_accents_or_case() {
        assert_eq!(key("École"), key("Ecole"));
        assert_eq!(key("Pierre dorée"), key("Pierre Dorée"));
        assert_eq!(key("L\u{2019}Enversin"), key("L'Enversin"));
    }

    #[test]
    fn dots_follow_equipment_status() {
        let list = [
            equipment("Ecole", EquipmentType::SkiSlope, EquipmentStatus::Open),
            equipment("Le S", EquipmentType::SkiSlope, EquipmentStatus::Partial),
            equipment(
                "Pierre dorée",
                EquipmentType::SkiTow,
                EquipmentStatus::Closed,
            ),
        ];
        let svg = render(&list, "/powpow").into_string();
        assert!(svg.contains(r#"src="/powpow/static/trail-map.webp?v="#));
        assert!(svg.contains(r#"loading="lazy""#));
        assert!(svg.contains("École · Ouverte"));
        assert!(svg.contains("Le S · Partielle"));
        assert!(svg.contains("Téléski Pierre Dorée · Fermé"));
        assert!(svg.contains("1 piste ouverte"));
        // Une piste absente de la base n'a pas de point.
        assert_eq!(svg.matches("<circle").count(), 3);
    }

    #[test]
    fn enversin_matches_whatever_the_apostrophe() {
        // La base écrit « L'Enversin », le plan 3D « L’Enversin ».
        let list = [equipment(
            "L'Enversin",
            EquipmentType::SkiSlope,
            EquipmentStatus::Partial,
        )];
        let svg = render(&list, "").into_string();
        assert!(svg.contains("L\u{2019}Enversin · Partielle"));
        assert_eq!(svg.matches("<circle").count(), 1);
    }

    #[test]
    fn difficulty_colors_follow_the_database_including_unknown_values() {
        let mut slope = equipment("Le S", EquipmentType::SkiSlope, EquipmentStatus::Open);
        for difficulty in [
            None,
            Some(PisteDifficulty::Bleue),
            Some(PisteDifficulty::Rouge),
            Some(PisteDifficulty::Noire),
        ] {
            slope.difficulty = difficulty;
            let svg = render(std::slice::from_ref(&slope), "").into_string();
            let color = difficulty.map_or("#65727b", PisteDifficulty::css_color);
            assert!(svg.contains(&format!(r#"stroke="{color}" data-i="4""#)));
        }
    }
}
