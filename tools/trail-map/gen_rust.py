import json
D=json.load(open('svgdata.json'))
COL={'green':'#148f57','blue':'#0673dd','red':'#dd2636'}
def f(v): return f'{v:.1f}'
items=[]
for idx,i in enumerate(D['items']):
    kind='EquipmentType::SkiSlope' if i['kind']=='run' else 'EquipmentType::SkiTow'
    color=f'"{COL[i["diff"]]}"' if i['diff'] else '""'
    tag=f'Some(({f(i["label"][0])}, {f(i["label"][1])}))' if i.get('label') else 'None'
    name=i['name'].replace('’',"\\u{2019}")
    items.append(f'''    Item {{
        index: {idx},
        kind: {kind},
        name: "{name}",
        color: {color},
        d: "{i['d']}",
        dot: ({f(i['dot'][0])}, {f(i['dot'][1])}),
        tag: {tag},
    }},''')
rs=f'''//! Mini-plan des pistes de la page d'accueil.
//!
//! Les tracés sont projetés depuis le plan 3D (`/plan/`), dans sa vue d'ouverture,
//! pour que l'on reconnaisse la station en passant de l'un à l'autre. Chaque piste et
//! chaque téléski porte un point coloré selon son état dans la table `equipments`.
//! Le fond est une capture du terrain 3D dans la même vue (`static/trail-map.webp`),
//! chargée en différé : les tracés et les points s'affichent tout de suite sans elle.
//! Le moteur `static/trail-3d.js`, chargé quand le plan approche de l'écran, drape
//! cette image sur le relief et fait légèrement tourner la vue au défilement ; il
//! déplace alors les éléments du SVG (repérés par `data-i`) pour qu'ils suivent.

use maud::{{Markup, html}};
use unicode_normalization::{{UnicodeNormalization, char::is_combining_mark}};

use crate::models::{{Equipment, EquipmentStatus, EquipmentType}};

const WIDTH: u32 = {D['W']};
const HEIGHT: u32 = {D['H']};
const TOP: (f32, f32) = ({f(D['top'][0])}, {f(D['top'][1])});
const FRONT: (f32, f32) = ({f(D['front'][0])}, {f(D['front'][1])});
const TOP_LABEL: &str = "SOMMET DU SAUZET · {D['alt']['top']} m";
const FRONT_LABEL: &str = "FRONT DE NEIGE · {D['alt']['front']} m";

struct Item {{
    /// Rang commun au SVG et au moteur 3D (`static/trail-3d.js`).
    index: usize,
    kind: EquipmentType,
    name: &'static str,
    /// Couleur de difficulté (pistes seulement).
    color: &'static str,
    d: &'static str,
    /// Position du point d'état : milieu de la piste, bas du téléski.
    dot: (f32, f32),
    /// Étiquette du téléski.
    tag: Option<(f32, f32)>,
}}

#[rustfmt::skip]
const ITEMS: &[Item] = &[
{chr(10).join(items)}
];

/// Rapproche les noms du plan et de la base : « École » = « Ecole », « Pierre dorée » = « Pierre Dorée ».
fn key(name: &str) -> String {{
    name.nfd()
        .filter(|c| !is_combining_mark(*c))
        .map(|c| if matches!(c, '\\'' | '\\u{{2019}}') {{ ' ' }} else {{ c }})
        .collect::<String>()
        .to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}}

fn status_of(equipments: &[Equipment], item: &Item) -> Option<EquipmentStatus> {{
    let wanted = key(item.name);
    equipments
        .iter()
        .find(|e| e.kind == item.kind && key(&e.name) == wanted)
        .map(|e| e.status)
}}

fn tag(x: f32, y: f32, text: &str, class: &str, index: &str) -> Markup {{
    // Largeur approchée : environ 9,6 px par caractère en 17 px gras.
    #[allow(clippy::cast_precision_loss)]
    let width = text.chars().count() as f32 * 9.6 + 20.0;
    html! {{
        g class=(class) data-i=(index) {{
            rect x=(format!("{{:.0}}", x - width / 2.0)) y=(format!("{{:.0}}", y - 14.0))
                width=(format!("{{width:.0}}")) height="28" rx="6" {{}}
            text x=(format!("{{x:.0}}")) y=(format!("{{:.0}}", y + 6.0)) text-anchor="middle" {{ (text) }}
        }}
    }}
}}

/// Fond du mini-plan, servi sous `/static/trail-map.webp`.
pub const BACKGROUND: &[u8] = include_bytes!("../static/trail-map.webp");
/// Moteur 3D du mini-plan et ses données (relief, caméra, tracés), sous `/static/trail-3d.js`.
pub const SCRIPT_3D: &str = include_str!("../static/trail-3d.js");

/// Le mini-plan, coloré selon l'état courant des équipements.
pub fn render(equipments: &[Equipment], prefix: &str) -> Markup {{
    let open = ITEMS
        .iter()
        .filter(|i| i.kind == EquipmentType::SkiSlope)
        .filter(|i| status_of(equipments, i) == Some(EquipmentStatus::Open))
        .count();
    let label = format!(
        "Plan des pistes de Saint-Hilaire : {{open}} piste{{}} ouverte{{}}",
        if open > 1 {{ "s" }} else {{ "" }},
        if open > 1 {{ "s" }} else {{ "" }}
    );
    html! {{
        div .trail-map-frame data-three={{(prefix) "/static/trail-3d.js"}} {{
        img .trail-map-bg src={{(prefix) "/static/trail-map.webp"}} alt="" loading="lazy" decoding="async"
            style="width:132.000%;height:128.000%;left:-16.000%;top:-14.000%";
        svg .trail-map-svg viewBox=(format!("0 0 {{WIDTH}} {{HEIGHT}}")) role="img" aria-label=(label)
            xmlns="http://www.w3.org/2000/svg" {{
            rect .tm-veil width=(WIDTH) height=(HEIGHT) {{}}
            @for item in ITEMS.iter().filter(|i| i.kind == EquipmentType::SkiSlope) {{
                path .tm-run.tm-halo data-i=(item.index) d=(item.d) {{}}
            }}
            @for item in ITEMS.iter().filter(|i| i.kind == EquipmentType::SkiSlope) {{
                path .tm-run stroke=(item.color) data-i=(item.index) d=(item.d) {{ title {{ (item.name) }} }}
            }}
            @for item in ITEMS.iter().filter(|i| i.kind == EquipmentType::SkiTow) {{
                path .tm-lift-halo data-i=(item.index) d=(item.d) {{}}
                path .tm-lift data-i=(item.index) d=(item.d) {{ title {{ "Téléski " (item.name) }} }}
            }}
            @for item in ITEMS {{
                @if let Some((x, y)) = item.tag {{
                    (tag(x, y, item.name, "tm-tag tm-lift-tag", &item.index.to_string()))
                }}
            }}
            @for item in ITEMS {{
                @if let Some(status) = status_of(equipments, item) {{
                    @let slope = item.kind == EquipmentType::SkiSlope;
                    circle class=(format!("tm-dot {{}}{{}}", status.css_class(), if slope {{ "" }} else {{ " tm-dot-lift" }}))
                        data-i=(item.index) cx=(item.dot.0) cy=(item.dot.1) r=(if slope {{ "7" }} else {{ "6" }}) {{
                        title {{
                            @if slope {{ (item.name) " · " (status.label_piste()) }}
                            @else {{ "Téléski " (item.name) " · " (status.label_tow()) }}
                        }}
                    }}
                }}
            }}
            (tag(TOP.0 + 128.0, TOP.1 - 34.0, TOP_LABEL, "tm-tag", "top"))
            (tag(FRONT.0 - 30.0, FRONT.1 + 40.0, FRONT_LABEL, "tm-tag", "front"))
        }}
        }}
    }}
}}

#[cfg(test)]
mod tests {{
    use super::*;

    fn equipment(name: &str, kind: EquipmentType, status: EquipmentStatus) -> Equipment {{
        Equipment {{ id: uuid::Uuid::new_v4(), name: name.into(), kind, status, difficulty: None }}
    }}

    #[test]
    fn names_match_without_accents_or_case() {{
        assert_eq!(key("École"), key("Ecole"));
        assert_eq!(key("Pierre dorée"), key("Pierre Dorée"));
        assert_eq!(key("L\\u{{2019}}Enversin"), key("L'Enversin"));
    }}

    #[test]
    fn dots_follow_equipment_status() {{
        let list = [
            equipment("Ecole", EquipmentType::SkiSlope, EquipmentStatus::Open),
            equipment("Le S", EquipmentType::SkiSlope, EquipmentStatus::Partial),
            equipment("Pierre dorée", EquipmentType::SkiTow, EquipmentStatus::Closed),
        ];
        let svg = render(&list, "/powpow").into_string();
        assert!(svg.contains(r#"src="/powpow/static/trail-map.webp""#));
        assert!(svg.contains(r#"loading="lazy""#));
        assert!(svg.contains("École · Ouverte"));
        assert!(svg.contains("Le S · Partielle"));
        assert!(svg.contains("Téléski Pierre Dorée · Fermé"));
        assert!(svg.contains("1 piste ouverte"));
        // Une piste absente de la base n'a pas de point.
        assert_eq!(svg.matches("<circle").count(), 3);
    }}

    #[test]
    fn enversin_matches_whatever_the_apostrophe() {{
        // La base écrit « L'Enversin », le plan 3D « L’Enversin ».
        let list = [equipment("L'Enversin", EquipmentType::SkiSlope, EquipmentStatus::Partial)];
        let svg = render(&list, "").into_string();
        assert!(svg.contains("L\\u{{2019}}Enversin · Partielle"));
        assert_eq!(svg.matches("<circle").count(), 1);
    }}
}}
'''
open('/home/claude/src/powpow/src/trail_map.rs','w').write(rs)
print(len(rs))
