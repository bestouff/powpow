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

Keep `credits.html` and the licence files in `lib/` with the game. The credits
describe the terrain, adapted geographical data, textures, fonts, and engine.
All game assets are local; no CDN is needed to run it.
