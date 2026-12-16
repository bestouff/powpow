# Mini-plan de l'accueil

Génère, depuis le plan 3D (`/plan/`), tout ce qu'utilise le mini-plan de la page d'accueil.
À relancer seulement si les tracés du jeu changent.

1. Servir le jeu sur `http://127.0.0.1:8765/` (avec `?qa`), puis `python3 capture3d.py` :
   capture la vue d'ouverture du jeu (`terrain.png`), la caméra, le relief et les tracés (`terrain3d.json`).
2. `python3 build3d.py` : calcule les tracés du SVG, découpe le fond (`trail-map.webp`)
   et prépare les données 3D (`trail-3d-data.json`).
3. `python3 gen_rust.py` : régénère `src/trail_map.rs`.
4. Copier `trail-map.webp` dans `static/`, et assembler le moteur :
   `python3 -c "open('../../static/trail-3d.js','w').write(open('trail-3d.src.js').read().replace('__DATA__',open('trail-3d-data.json').read()))"`

Dépendances : Playwright avec Chrome, Pillow.
