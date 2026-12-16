"""Regenerate geometry while preserving the renderer and its tests."""

import argparse
import json
from pathlib import Path

HERE = Path(__file__).resolve().parent
BEGIN = "// BEGIN GENERATED GEOMETRY (tools/trail-map/gen_rust.py)"
END = "// END GENERATED GEOMETRY"


def rust_string(value):
    escaped = []
    for char in value:
        if char in ('"', "\\"):
            escaped.append("\\" + char)
        elif not char.isprintable():
            escaped.append(f"\\u{{{ord(char):x}}}")
        else:
            escaped.append(char)
    return '"' + "".join(escaped) + '"'


def geometry(data):
    items = []
    for index, item in enumerate(data["items"]):
        kind = "SkiSlope" if item["kind"] == "run" else "SkiTow"
        tag = item.get("label")
        tag = f"Some(({tag[0]:.1f}, {tag[1]:.1f}))" if tag else "None"
        items.append(f'''    Item {{
        index: {index},
        kind: EquipmentType::{kind},
        name: {rust_string(item["name"])},
        d: {rust_string(item["d"])},
        dot: ({item["dot"][0]:.1f}, {item["dot"][1]:.1f}),
        tag: {tag},
    }},''')
    style = ";".join(f"{key}:{data['img'][key]:.3f}%" for key in ("width", "height", "left", "top"))
    return f'''const WIDTH: u32 = {data["W"]};
const HEIGHT: u32 = {data["H"]};
const TOP: (f32, f32) = ({data["top"][0]:.1f}, {data["top"][1]:.1f});
const FRONT: (f32, f32) = ({data["front"][0]:.1f}, {data["front"][1]:.1f});
const TOP_LABEL: &str = "SOMMET DU SAUZET · {data['alt']['top']} m";
const FRONT_LABEL: &str = "FRONT DE NEIGE · {data['alt']['front']} m";

struct Item {{
    /// Rang commun au SVG et au moteur 3D (`static/trail-3d.js`).
    index: usize,
    kind: EquipmentType,
    name: &'static str,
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
const BACKGROUND_STYLE: &str = {rust_string(style)};
'''


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--input", type=Path, default=HERE / "svgdata.json")
    parser.add_argument("--output", type=Path, default=HERE.parent.parent / "src/trail_map.rs")
    args = parser.parse_args()
    source = args.output.read_text(encoding="utf-8")
    before, remainder = source.split(BEGIN, 1)
    _, after = remainder.split(END, 1)
    data = json.loads(args.input.read_text(encoding="utf-8"))
    args.output.write_text(before + BEGIN + "\n" + geometry(data) + END + after, encoding="utf-8")
    print(args.output)


if __name__ == "__main__":
    main()
