# Saint-Hilaire 3D trail map

These files come from the contributor's `plan.zip`, supplied for the
`riderfou/powpow` `plan-des-pistes` branch on 16 December 2026.
Original archive SHA-256:
`3cbbe189d33421a1e9f8725b374bf9734cf5c1d7533da1e9073db08d53180e4c`.

PowPow serves this directory under `/plan/` when `PLAN_DIRECTORY` points to it.
`js/ouverture.js` reads the neighbouring `../api/equipments` endpoint for opening
statuses and difficulties, preserving a reverse proxy's path prefix.

The integration uses PowPow's difficulties instead of the classifications in the
source geometry export. Unavailable classifications appear in grey. The source
geometry still supplies route shapes and gameplay dimensions.

The route geometry was refreshed from the OpenStreetMap API on 18 December 2026.
Les Gélinottes now starts at the updated junction on the Sauzet lift; its shared
exit through the liaison and École is retained. The Sauzet lift includes that
junction. `assets/pistes.json` records the source way versions and retrieval date.
Use `python3 tools/trail-map/update_pistes.py` from the repository root to refresh
the geometry (requires `pyproj`), then follow `tools/trail-map/README.md` to
regenerate the homepage mini-map. Update the extraction date in the credits too.

Keep `credits.html` and the licence files in `lib/` with the game. The credits
describe the terrain, adapted geographical data, textures, fonts, and engine.
All game assets are local; no CDN is needed to run it.
