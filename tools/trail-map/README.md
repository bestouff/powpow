# Mini-plan de l'accueil

Génère, depuis le plan 3D (`/plan/`), tout ce qu'utilise le mini-plan de la page d'accueil.
À relancer seulement si les tracés du jeu changent.

Pour actualiser les tracés depuis OpenStreetMap, installer `pyproj`, puis lancer
`python3 tools/trail-map/update_pistes.py`. Le script conserve les noms, les
dimensions de jeu et les sorties communes des parcours. Il actualise les
coordonnées Lambert-93 dans `plan/assets/pistes.json` et y indique les versions
des chemins OSM. `--source /chemin/extraction.json` permet de réutiliser une
extraction JSON de l’API OSM. Vérifier les modifications, actualiser la date dans
`plan/credits.html`, puis régénérer les trois fichiers du mini-plan ci-dessous.

Depuis la racine du dépôt :

1. Installer les dépendances : `python3 -m pip install playwright Pillow`, puis
   `python3 -m playwright install chromium`.
2. Servir les fichiers fournis : `python3 -m http.server 8765 --directory plan`.
3. Dans un autre terminal, `python3 tools/trail-map/capture3d.py` capture la vue
   d'ouverture (`terrain.png`), la caméra, le relief et les tracés (`terrain3d.json`).
   Pour capturer le jeu via PowPow :
   `python3 tools/trail-map/capture3d.py --url 'http://127.0.0.1:3000/plan/?qa'`.
   `--browser /chemin/vers/chromium` permet de choisir un navigateur déjà installé.
4. `python3 tools/trail-map/build3d.py` calcule le SVG et écrit directement
   `static/trail-map.webp` et `static/trail-3d.js`.
5. `python3 tools/trail-map/gen_rust.py` régénère uniquement la géométrie de
   `src/trail_map.rs`, en conservant le rendu, les difficultés issues de la base,
   et les tests. Terminer par `cargo fmt`.

Les chemins sont relatifs aux scripts, quel que soit le répertoire courant.
Les intermédiaires sont ignorés par Git. Les trois fichiers générés doivent être
livrés ensemble. Pour modifier seulement le moteur, conserver les données JSON
existantes et assembler le nouveau `trail-3d.src.js` avec celles-ci.

Test de synchronisation des états et difficultés :
`node --test tools/trail-map/ouverture.test.cjs`.

Tests des étiquettes, points et sélections masqués par le relief :
`node --test tools/trail-map/map-occlusion.test.cjs`.
Pour vérifier aussi les pixels WebGL (couleurs et surbrillance), servir la racine
du dépôt avec `python3 -m http.server 8765`, puis ouvrir
`http://localhost:8765/tools/trail-map/map-depth.html`. La page doit afficher `PASS`.
