"""Refresh the game's OSM geometry, retaining its named courses and shared exits."""

import argparse
from datetime import datetime, timezone
import json
from pathlib import Path
from urllib.parse import urlencode
from urllib.request import Request, urlopen

from pyproj import Transformer

ROOT = Path(__file__).resolve().parents[2]
PACK = ROOT / "plan/assets/pistes.json"
API = "https://api.openstreetmap.org/api/0.6/"

# Courses continue to the foot of a lift. Adjacent ways meet at OSM nodes:
# Gélinottes -> liaison -> École; Goulet -> Le S; Pierre Aigue -> Enversin -> Le S.
COURSES = {
    211913635: [211913635, 259423835, 211913645],
    211913642: [211913642, 211913637],
    259423833: [211913632, 259423833, 211913637],
}


def download(kind, ids):
    url = API + kind + ".json?" + urlencode({kind: ",".join(map(str, sorted(ids)))})
    request = Request(url, headers={"User-Agent": "PowPow trail geometry refresh"})
    with urlopen(request, timeout=90) as response:
        return json.load(response)["elements"]


def join_ways(ids, ways):
    nodes = list(ways[ids[0]]["nodes"])
    for way_id in ids[1:]:
        following = ways[way_id]["nodes"]
        # Use the last common node: a shortcut can share both its entrance and
        # exit with the main piste, but must rejoin at its exit.
        junction = next((i for i in range(len(nodes) - 1, -1, -1) if nodes[i] in following), None)
        if junction is None:
            raise ValueError(f"Disconnected course {ids}: way {way_id} has no shared node")
        nodes = nodes[:junction + 1] + following[following.index(nodes[junction]) + 1:]
    if len(nodes) < 2 or any(a == b for a, b in zip(nodes, nodes[1:])):
        raise ValueError(f"Invalid course geometry: {ids}")
    return nodes


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--source", type=Path, help="Use an OSM API JSON snapshot instead of downloading")
    args = parser.parse_args()
    pack = json.loads(PACK.read_text(encoding="utf-8"))
    entries = pack["runs"] + pack["lifts"]
    way_ids = {int(entry["id"].removeprefix("osm-")) for entry in entries}
    way_ids.update(way for course in COURSES.values() for way in course)
    if args.source:
        elements = json.loads(args.source.read_text(encoding="utf-8"))["elements"]
    else:
        elements = download("ways", way_ids)
        node_ids = {node for way in elements for node in way["nodes"]}
        elements.extend(download("nodes", node_ids))
    ways = {item["id"]: item for item in elements if item["type"] == "way"}
    nodes = {item["id"]: item for item in elements if item["type"] == "node"}
    project = Transformer.from_crs("EPSG:4326", pack["crs"], always_xy=True)
    for entry in entries:
        way_id = int(entry["id"].removeprefix("osm-"))
        tags = ways[way_id].get("tags", {})
        expected = "piste:type" if entry in pack["runs"] else "aerialway"
        if expected not in tags:
            raise ValueError(f"Way {way_id} is no longer a piste/lift; review the course")
        route = join_ways(COURSES.get(way_id, [way_id]), ways)
        points = []
        for node_id in route:
            node = nodes[node_id]
            point = [round(v, 2) for v in project.transform(node["lon"], node["lat"])]
            # The bundled 2 m terrain covers this Lambert-93 rectangle.
            if not (923000 < point[0] < 929000 and 6470000 < point[1] < 6475000):
                raise ValueError(f"Node {node_id} is outside the game's terrain")
            points.append(point)
        if points != entry["points"]:
            print(f"{entry['name']}: {len(entry['points'])} -> {len(points)} points")
        entry["points"] = points
    pack["osm"] = {
        "api": API,
        "retrieved": datetime.now(timezone.utc).date().isoformat(),
        "ways": [
            {key: ways[way_id][key] for key in ("id", "version", "timestamp")}
            for way_id in sorted(way_ids)
        ],
    }
    PACK.write_text(json.dumps(pack, ensure_ascii=False, separators=(",", ":")) + "\n", encoding="utf-8")
    print(PACK)


if __name__ == "__main__":
    main()
