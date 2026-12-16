(function (global) {
  'use strict';

  const categories = {
    green: 'Verte', blue: 'Bleue', red: 'Rouge', black: 'Noire'
  };
  const weather = {
    day: ['Jour', 'sun'], sunset: ['Soleil bas', 'sunset'], night: ['Nuit', 'moon'], snow: ['Neige', 'snow']
  };
  const liftTypes = {
    chair_lift: 'Télésiège', drag_lift: 'Téléski', platter: 'Téléski à sellette',
    t_bar: 'Téléski à arbalètes', j_bar: 'Téléski à selle', rope_tow: 'Fil-neige',
    magic_carpet: 'Tapis roulant', gondola: 'Télécabine', cable_car: 'Téléphérique'
  };
  const icons = {
    sun: 'M12 2v3m0 14v3M2 12h3m14 0h3M5 5l2 2m10 10 2 2M5 19l2-2M17 7l2-2 M12 7a5 5 0 1 1 0 10 5 5 0 0 1 0-10Z',
    sunset: 'M2 17h20M6 17a6 6 0 1 1 12 0M12 3v3M3 9l2 2m14 0 2-2M5 21h14',
    moon: 'M21 13A9 9 0 1 1 11 3a8 8 0 0 0 10 10Z',
    snow: 'M12 2v20M3.3 7l17.4 10M3.3 17 20.7 7M8 3.5l4 4 4-4M8 20.5l4-4 4 4',
    sound: 'M3 9h4l5-4v14l-5-4H3Zm13-1a6 6 0 0 1 0 8m3-11a10 10 0 0 1 0 14',
    mute: 'M3 9h4l5-4v14l-5-4H3Zm13 0 5 6m0-6-5 6',
    flag: 'M5 22V3h14l-3 5 3 5H5',
    play: 'M8 5l12 7-12 7Z',
    pause: 'M9 5v14m6-14v14',
    arrow: 'M4 12h15m-6-6 6 6-6 6',
    return: 'M20 12H5m6-6-6 6 6 6',
    lift: 'M3 4h18M10 4v7h6v5H7m0-7v7m0 0v3m9-3v3M7 16h10',
    close: 'm6 6 12 12M6 18 18 6',
    book: 'M12 6C9 4 6 3.7 2 5v14c4-1.3 7-1 10 1 3-2 6-2.3 10-1V5c-4-1.3-7-1-10 1Zm0 0v14',
    globe: 'M12 2a10 10 0 1 0 0 20 10 10 0 0 0 0-20ZM3 12h18M12 2c-5 6-5 14 0 20 5-6 5-14 0-20Z',
    board: 'M21 4c1 1 1 3-1 5L9 20c-4 4-9-1-5-5L15 4c2-2 5-2 6 0ZM8 10l6 6M10 8l6 6',
    wing: 'M2 9a13.5 13.5 0 0 1 20 0c-6-2-14-2-20 0Zm1 1 9 10 9-10m-9 3v7'
  };

  function icon(name) {
    return '<svg aria-hidden="true" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="' + icons[name] + '"/></svg>';
  }

  const escape = value => String(value ?? '').replace(/[&<>"']/g, c => ({
    '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;'
  })[c]);
  const formatNum = new Intl.NumberFormat('fr-FR');
  const number = value => Number.isFinite(value) ? formatNum.format(Math.round(value)) : '—';
  const unit = (value, label) => Number.isFinite(value) ? number(value) + ' ' + label : '—';
  const distance = value => Number.isFinite(value) && value >= 1000
    ? (value / 1000).toLocaleString('fr-FR', {maximumFractionDigits: 2}) + ' km'
    : unit(value, 'm');
  const sectorsOf = run => String(run.sector ?? '').split(/\s*\/\s*/).filter(Boolean);

  function duration(seconds) {
    if (!Number.isFinite(seconds)) return '—';
    const hundredths = Math.max(0, Math.round(seconds * 100));
    const whole = Math.floor(hundredths / 100);
    return Math.floor(whole / 60) + '′' + String(whole % 60).padStart(2, '0') + '″' + String(hundredths % 100).padStart(2, '0');
  }

  function load(key, fallback) {
    try {
      return JSON.parse(localStorage.getItem('hilaire.' + key)) ?? fallback;
    } catch {
      return fallback;
    }
  }

  function save(key, value) {
    try {
      localStorage.setItem('hilaire.' + key, JSON.stringify(value));
    } catch {
      // La descente reste jouable lorsque le stockage est bloqué.
    }
  }

  function button(action, label, options = {}) {
    const {art, classes, pressed, disabled} = options;
    return '<button type="button" class="cl-button' + (classes ? ' ' + classes : '') + '" data-cl="' + action + '"'
      + (pressed !== undefined ? ' aria-pressed="' + pressed + '"' : '')
      + (disabled ? ' disabled' : '') + '>' + (art ? icon(art) : '') + label + '</button>';
  }

  const state = (item, kind) => global.Ouverture?.dot(item?.status, kind) || '';
  const stateText = (item, kind) => {
    const text = global.Ouverture?.label(item?.status, kind);
    return text ? '<span class="cl-state cl-state-' + item.status + '">' + state(item, kind) + text + '</span>' : '';
  };

  function level(ride) {
    const difficulty = categories[ride.difficulty] ? ride.difficulty : 'other';
    return '<span class="cl-level ' + difficulty + '"><i></i>' + (categories[difficulty] || 'Non renseignée') + '</span>';
  }

  function selectionBox(name, title, values, active) {
    return '<label class="cl-filter"><span>' + title + '</span><select data-filter="' + name + '">'
      + Object.entries(values).map(([v, label]) => '<option value="' + escape(v) + '"'
        + (String(active) === v ? ' selected' : '') + '>' + escape(label) + '</option>').join('')
      + '</select></label>';
  }

  function mount(root, api) {
    root.classList.add('cl-app');
    const sound = global.HilaireSound;
    let mode = 'map';
    let selected = Number.isInteger(api.selected) && api.runs?.[api.selected]
      ? api.selected : -1;
    let tab = 'runs', sector = '', difficulty = '';
    let sky = load('weather', 'day');
    if (!Object.hasOwn(weather, sky)) sky = 'day';
    let audible = load('audio', true) !== false;
    let panel = 'closed', liftId = null;
    let dialog = null;
    let prior = null;
    let result = null;
    let issue = '';
    let loadingText = '';
    let previousHud = {};
    let record = false;
    const records = load('records', {}) || {};
    let hudFields = [];
    let meters = {};
    const runIndex = () => api.runs?.[selected];
    const recordKey = run => 'piste-' + (run.id ?? run.name);
    const places = () => Array.isArray(api.places) ? api.places.filter(name => typeof name === 'string' && name) : [];

    function toolbar() {
      const soundLabel = audible ? 'Son activé' : 'Son coupé';
      return '<nav class="cl-tools" aria-label="Ambiance">'
        + '<div class="cl-weather" role="group" aria-label="Lumière et météo">'
        + Object.entries(weather).map(([id, [label, art]]) =>
          '<button type="button" class="cl-tool" data-cl="weather-' + id + '" title="' + label + '" aria-label="' + label
          + '" aria-pressed="' + (sky === id) + '">' + icon(art) + '<span>' + label + '</span></button>').join('')
        + '</div><button type="button" class="cl-tool cl-sound" data-cl="audio" aria-label="' + soundLabel
        + '" title="' + soundLabel + '" aria-pressed="' + audible + '">' + icon(audible ? 'sound' : 'mute') + '</button>'
        + '</nav>';
    }

    function masthead() {
      return '<header class="cl-masthead">'
        + '<div class="cl-region"><span class="cl-wing">' + icon('wing') + '</span> Chartreuse · Isère</div>'
        + '<h1>SAINT-<span>HILAIRE</span><em>DU TOUVET</em></h1>'
        + '<p class="cl-script">Les Petites Roches en hiver.</p>'
        + '</header>';
    }

    function liftName(lift) {
      if (lift.type === 'chair_lift') {
        return 'Télésiège ' + (lift.detachable ? 'débrayable' : 'fixe') + (lift.seats > 1 ? ' · ' + lift.seats + ' places' : '');
      }
      if (lift.type === 'platter') return lift.detachable ? 'Téléski débrayable' : 'Téléski à perches fixes';
      return liftTypes[lift.type] || lift.type;
    }

    function liftSummary(lift) {
      return '<section class="cl-launch"><div class="cl-launch-body"><div class="cl-caption">'
        + escape(liftName(lift)) + (lift.estimated ? ' · Tracé estimé' : '') + stateText(lift, 'lift') + '</div><h2>' + escape(lift.name)
        + '</h2><dl class="cl-facts"><div><dt>Départ</dt><dd>' + unit(lift.low,'m')
        + '</dd></div><div><dt>Arrivée</dt><dd>' + unit(lift.high,'m')
        + '</dd></div><div><dt>Dénivelé</dt><dd>' + unit(lift.high-lift.low,'m') + '</dd></div></dl></div>'
        + '<div class="cl-launch-actions">' + button('tour','Survol 3D',{art:'lift',classes:'cl-primary'})
        + button('back-runs','Les pistes',{art:'flag',classes:'cl-secondary'}) + '</div></section>';
    }

    function focusLift(i) {
      if (mode!=='map' || liftId===i) return;
      liftId=i;
      render({keepScroll:true});
    }

    function tour(i) {
      mode='tour';
      liftId=i;
      panel='closed';
      render();
    }

    function overview() {
      const l=api.lifts[liftId];
      const links=(l.near || []).map(i=>button('link-'+i,escape(api.runs[i].name),{classes:'cl-quiet'})).join('');
      return toolbar() + '<div class="cl-tour"><div class="cl-region">' + icon('lift') + escape(l.name) + ' · ' + escape(liftName(l)) + '</div>'
       + '<progress max="1" value="0" aria-label="Survol"></progress><div>' + button('stop-tour','Retour au plan',{classes:'cl-quiet',art:'return'})
       + (links?'<span>Départs proches</span>'+links:'')+'</div></div>';
    }

    function routeSummary(run) {
      if (liftId !== null) return liftSummary(api.lifts[liftId]);
      if (!run) return '<section class="cl-launch cl-launch-empty" aria-label="Choisir une piste"><div class="cl-launch-body">'
        + '<div class="cl-caption"><span>Plan des pistes</span></div><h2>Choisis une piste</h2>'
        + '<p class="cl-pick-hint">Touche un tracé sur le plan ou ouvre la liste.</p></div><div class="cl-launch-actions">'
        + button('catalog', (panel === 'catalog' ? 'Fermer le plan' : 'Pistes et remontées'), {
          art: panel === 'catalog' ? 'close' : 'flag', classes: 'cl-primary', pressed: panel === 'catalog'
        })
        + '</div></section>';
      const best = records[recordKey(run)];
      return '<section class="cl-launch" aria-label="Piste choisie"><div class="cl-launch-body">'
        + '<div class="cl-caption"><span>' + escape(run.sector) + '</span>' + stateText(run, 'run') + level(run) + '</div>'
        + '<h2>' + escape(run.name) + '</h2><dl class="cl-facts">'
        + '<div><dt>Distance</dt><dd>' + distance(run.length) + '</dd></div>'
        + '<div><dt>Dénivelé</dt><dd>' + unit(run.drop, 'm') + '</dd></div>'
        + '<div><dt>Départ</dt><dd>' + unit(run.start, 'm') + '</dd></div>'
        + '</dl>' + (run.estimated ? '<p class="cl-estimated">Tracé estimé</p>' : '')
        + (best && Number.isFinite(best.time) ? '<p class="cl-record">Record local ' + duration(best.time) + '</p>' : '')
        + '</div><div class="cl-launch-actions">'
        + button('play', 'Descendre', {art: 'play', classes: 'cl-primary'})
        + button('catalog', (panel === 'catalog' ? 'Fermer le plan' : 'Pistes et remontées'), {
          art: panel === 'catalog' ? 'close' : 'flag', classes: 'cl-secondary', pressed: panel === 'catalog'
        })
        + '</div></section>';
    }

    function catalogList() {
      const sectorOptions = {'': 'Tous'};
      for (const value of [...new Set((api.runs || []).flatMap(sectorsOf))].sort()) {
        sectorOptions[value] = value;
      }
      if (tab === 'lifts') {
        return '<div class="cl-catalog-items" tabindex="0" role="region" aria-label="Liste des remontées">'
          + ((api.lifts || []).map((lift, i) => button('lift-' + i, '<span><strong>'
            + state(lift, 'lift') + escape(lift.name) + '</strong><small>' + escape(liftName(lift))
            + (lift.estimated ? ' · Tracé estimé' : '') + '</small></span>', {art: 'lift', classes: 'cl-lift'})).join('')
            || '<p class="cl-empty" role="status">Aucune remontée disponible.</p>') + '</div>';
      }
      const matches = (api.runs || []).map((run, i) => ({run, i})).filter(({run}) =>
        (!sector || sectorsOf(run).includes(sector)) && (!difficulty || run.difficulty === difficulty));
      return '<div class="cl-filters">'
        + selectionBox('sector', 'Secteur', sectorOptions, sector)
        + selectionBox('difficulty', 'Difficulté', {'': 'Toutes', ...categories}, difficulty)
        + '</div><p class="cl-count" role="status">' + matches.length
        + (matches.length === 1 ? ' descente' : ' descentes') + '</p>'
        + '<div class="cl-catalog-items" tabindex="0" role="region" aria-label="Sélectionner une piste">'
        + (matches.map(({run, i}) => '<button type="button" class="cl-route" data-cl="route-' + i
          + '" aria-pressed="' + (i === selected) + '">' + level(run)
          + '<span><strong>' + state(run, 'run') + escape(run.name) + '</strong><small>' + escape(run.sector) + '</small></span>'
          + '<span class="cl-distance">' + distance(run.length) + '</span></button>').join('')
          || '<p class="cl-empty" role="status">Aucune piste ne correspond à ces filtres.</p>')
        + '</div>';
    }

    function catalog() {
      return '<section class="cl-catalog" aria-label="Pistes et remontées"><div class="cl-catalog-head">'
        + '<div role="group" aria-label="Afficher sur le plan">'
        + button('catalog-runs', 'Pistes', {art: 'flag', pressed: tab === 'runs'})
        + button('catalog-lifts', 'Remontées', {art: 'lift', pressed: tab === 'lifts'})
        + '</div>' + button('catalog', '<span class="cl-sr-only">Fermer le plan</span>', {art: 'close', classes: 'cl-close'})
        + '</div>' + catalogList() + '</section>';
    }

    function footer() {
      return '<footer class="cl-footer">'
        + button('help', 'Commandes', {art: 'book', classes: 'cl-quiet'})
        + '<a href="credits.html" class="cl-quiet" aria-label="© OpenStreetMap, sources et crédits du jeu">© OpenStreetMap <span class="cl-credit-word">· Crédits</span></a>'
        + '</footer>';
    }

    function showPlace(){
      if (mode === 'map') {
        const from = document.activeElement?.dataset.cl;
        panel = 'closed';
        sound?.scene(api.place === 'Vol libre' ? 'flight' : 'map');
        let focus;
        if (from === 'flight') focus = '.cl-flight [data-cl="recenter"]';
        if (from === 'village') focus = '.cl-visit button[aria-pressed="true"]';
        if (from?.startsWith('visit-')) focus = '.cl-visit button[aria-pressed="true"]';
        if (from === 'recenter') focus = '.cl-board [data-cl="recenter"]';
        render({focus});
      }
    }

    function showMap() {
      if (api.place === 'Vol libre') return toolbar() + footer()
        + '<div class="cl-visit cl-flight"><div class="cl-region">' + icon('wing')
        + 'Vol libre</div><div>'
        + button('recenter', 'Retour au plan', {art: 'return', classes: 'cl-quiet'})
        + (global.HilaireTouch?.active
          ? button('flight-slow', 'Plus lent', {classes: 'cl-quiet'}) + button('flight-fast', 'Plus vite', {classes: 'cl-quiet'})
            + '<p class="cl-flight-controls">Glisser pour tourner · Pincer pour zoomer</p>'
          : '<p class="cl-flight-controls">Glisser ou ← → pour tourner · Molette pour zoomer · ↑ ↓ pour régler la vitesse</p>')
        + '</div></div>';
      if (api.place) return toolbar() + footer() + '<div class="cl-visit"><div class="cl-region">' + icon('globe')
        + escape(api.place) + '</div><div>'
        + places().map((name, i) => button('visit-' + i, escape(name), {
          classes: api.place === name ? 'cl-primary' : 'cl-secondary', pressed: api.place === name
        })).join('')
        + button('recenter','Retour au plan',{art:'return',classes:'cl-quiet'}) + '</div></div>';
      const run = runIndex();
      return masthead() + toolbar() + footer()
        + '<div class="cl-board"><div class="cl-map-hint">' + (api.village ? button('village', places()[0] ? 'Survoler le village' : 'Survoler la station', {
          art: 'wing', classes: 'cl-reset'
        }) : '') + (api.flight ? button('flight', 'Vol libre', {
          art: 'wing', classes: 'cl-reset'
        }) : '') + (api.resetView ? button('recenter', 'Recentrer', {
          art: 'globe', classes: 'cl-reset'
        }) : '') + '<span>' + (global.HilaireTouch?.active ? '1 doigt : tourner · 2 doigts : zoomer, déplacer' : 'Glisser pour tourner · Molette pour zoomer') + '</span></div>'
        + (panel === 'catalog' ? catalog() : '') + routeSummary(run) + '</div>';
    }

    function showHud(run) {
      return '<section class="cl-hud" aria-label="Descente"><div class="cl-hud-title">'
        + (run ? level(run) : '') + '<strong>' + escape(run?.name ?? 'Descente') + '</strong>'
        + '</div><div class="cl-hud-time"><small>Chrono</small><span data-hud="time">0′00″00</span></div>'
        + '<div class="cl-hud-position"><span><strong data-hud="remaining">—</strong><small>jusqu’à l’arrivée</small></span>'
        + '<span><strong data-hud="altitude">—</strong><small>altitude</small></span></div>'
        + '<div class="cl-hud-speed"><strong data-hud="speed">0</strong><span>km/h</span></div>'
        + '<div class="cl-hud-score"><strong data-hud="score">0</strong><small>points</small></div>'
        + '<div class="cl-hud-extra"><span data-hud="gates"></span><span data-hud="trick"></span></div>'
        + '<div class="cl-boost"><span>ÉLAN</span><meter data-meter="boost" min="0" max="1" value="0" aria-label="Élan"></meter></div>'
        + '<div class="cl-charge" hidden><span>CHARGE DU SAUT</span><meter data-meter="charge" min="0" max="1" value="0" aria-label="Charge du saut"></meter></div>'
        + '<progress class="cl-progress" data-meter="progress" max="1" value="0" aria-label="Progression"></progress>'
        + button('pause', '<span class="cl-sr-only">Pause</span>', {art: 'pause', classes: 'cl-in-game'}) + '</section>';
    }

    function controls() {
      if (global.HilaireTouch?.active) return '<ul class="cl-command-list">'
        + '<li><span><kbd>Pouce</kbd></span><b>Glisse à gauche ou à droite pour tourner, vers le haut pour accélérer, vers le bas pour freiner</b></li>'
        + '<li><span><kbd>Saut</kbd></span><b>Maintiens, puis relâche pour sauter</b></li>'
        + '<li><span><kbd>↺</kbd><kbd>↻</kbd></span><b>Choisir la rotation</b></li>'
        + '<li><span><kbd>Indy</kbd><kbd>Method</kbd></span><b>Saisir la planche en vol</b></li>'
        + '<li><span><kbd>Élan</kbd> + <kbd>Indy</kbd><kbd>Method</kbd></span><b>Frontflip et backflip</b></li>'
        + '<li><span><kbd>Élan</kbd></span><b>Utiliser l’élan</b></li>'
        + '<li><span><kbd>❚❚</kbd></span><b>Pause, recommencer, retour au plan</b></li>'
        + '</ul>';
      return '<ul class="cl-command-list">'
        + '<li><span><kbd>Z</kbd><kbd>S</kbd><kbd>Q</kbd><kbd>D</kbd></span><b>Accélérer, freiner et tourner</b></li>'
        + '<li><span><kbd>Espace</kbd></span><b>Maintiens, puis relâche pour sauter</b></li>'
        + '<li><span><kbd>←</kbd><kbd>→</kbd></span><b>Choisir la rotation</b></li>'
        + '<li><span><kbd>↑</kbd><kbd>↓</kbd></span><b>Saisir la planche en vol</b></li>'
        + '<li><span><kbd>Maj</kbd> + <kbd>↑</kbd><kbd>↓</kbd></span><b>Frontflip et backflip</b></li>'
        + '<li><span><kbd>Maj</kbd></span><b>Utiliser l’élan</b></li>'
        + '<li><span><kbd>B</kbd> <kbd>H</kbd> <kbd>R</kbd></span><b>Caméra, HUD, recommencer</b></li>'
        + '<li><span><kbd>Échap</kbd></span><b>Mettre en pause</b></li>'
        + '</ul>';
    }

    function pop(title, content, closable) {
      return '<div class="cl-scrim"><section role="dialog" aria-modal="true" aria-labelledby="cl-dialog-title" tabindex="-1" class="cl-dialog">'
        + (closable ? button('close', '<span class="cl-sr-only">Fermer</span>', {art: 'close', classes: 'cl-close'}) : '')
        + '<h2 id="cl-dialog-title">' + title + '</h2>' + content + '</section></div>';
    }

    function modal() {
      if (dialog === 'help') return pop('Commandes de glisse', controls()
        + button('close', 'Compris', {classes: 'cl-primary'}), true);
      if (mode === 'pause') return pop('Pause', '<p>' + escape(runIndex()?.name) + '</p><div class="cl-stack">'
        + button('resume', 'Reprendre', {art: 'play', classes: 'cl-primary'})
        + button('play', 'Recommencer la piste', {art: 'flag'})
        + button('help', 'Commandes', {art: 'book'})
        + button('home', 'Retour au plan', {art: 'return'}) + '</div>' + toolbar(), false);
      if (mode === 'result') {
        const {time, peak, score, tricks, bestTrick} = result || {};
        return pop('Arrivée', '<p>' + escape(runIndex()?.name) + (record ? ' · Nouveau record' : '') + '</p>'
          + '<dl class="cl-results"><div><dt>Chrono</dt><dd>' + duration(time) + '</dd></div>'
          + '<div><dt>Vitesse de pointe</dt><dd>' + unit(peak, 'km/h') + '</dd></div>'
          + '<div><dt>Score</dt><dd>' + number(score) + '</dd></div>'
          + '<div><dt>Sauts</dt><dd>' + number(tricks) + '</dd></div></dl>'
          + (bestTrick ? '<p>Meilleure figure · ' + escape(bestTrick) + '</p>' : '')
          + '<div class="cl-stack">' + button('play', 'Recommencer', {art: 'play', classes: 'cl-primary'})
          + button('home', 'Retour au plan', {art: 'return'}) + '</div>', false);
      }
      if (mode === 'error') return pop('Le jeu s’est arrêté', '<p role="alert">' + escape(issue) + '</p>'
        + button('home', 'Retour au plan', {art: 'return', classes: 'cl-primary'}), false);
      if (mode === 'loading') return pop('Sur le départ', '<p role="status">' + escape(loadingText || 'Préparation de la piste…') + '</p>', false);
      return '';
    }

    function render({focus, keepScroll, focusDialog} = {}) {
      const list = root.querySelector('.cl-catalog-items');
      const scroll = keepScroll ? list?.scrollTop : 0;
      root.classList.toggle('cl-running', mode === 'ride');
      const screen = mode === 'map' ? showMap() : mode === 'tour' ? overview() : ['ride', 'pause'].includes(mode) ? showHud(runIndex()) : '';
      const overlay = modal();
      root.innerHTML = '<div class="cl-content"' + (overlay ? ' inert' : '') + '>' + screen + '</div>' + overlay;
      const newList = root.querySelector('.cl-catalog-items');
      if (newList && scroll) newList.scrollTop = scroll;
      hudFields = [...root.querySelectorAll('[data-hud]')];
      meters = Object.fromEntries([...root.querySelectorAll('[data-meter]')].map(el => [el.dataset.meter, el]));
      if (mode === 'ride' || mode === 'pause') hud(previousHud);
      if (focusDialog) root.querySelector('.cl-dialog')?.focus({preventScroll: true});
      if (focus) root.querySelector(focus)?.focus({preventScroll: true});
    }

    function select(i, requested = false) {
      if (!api.runs?.[i]) return;
      if (i === selected && !requested && liftId===null) return;
      if(liftId!==null)tab='runs';
      liftId=null;
      selected = i;
      if (mode !== 'map') return;
      const focus = requested ? '[data-cl="route-' + i + '"]' : undefined;
      render({keepScroll: true, focus});
      if (requested) api.select?.(i);
    }

    function hud(data = {}) {
      previousHud = data;
      if (!['ride', 'pause'].includes(mode)) return;
      const entries = {
        time: duration(data.time),
        speed: number(data.speed ?? 0),
        score: number(data.score ?? 0),
        remaining: distance(Math.max(0, data.remaining ?? NaN)),
        altitude: unit(data.altitude, 'm'),
        gates: data.gateTotal > 0 ? number(data.gates ?? 0) + '/' + number(data.gateTotal) + ' portes' : '',
        trick: data.trick || ''
      };
      for (const el of hudFields) {
        const value = entries[el.dataset.hud];
        if (el.textContent !== value) el.textContent = value;
      }
      for (const key of ['charge', 'boost', 'progress']) {
        const meter = meters[key];
        if (!meter) continue;
        const value = Math.min(1, Math.max(0, data[key] || 0));
        if (Math.abs(meter.value - value) > .005) meter.value = value;
        if (key === 'charge') meter.parentElement.hidden = value < .01;
        if (key === 'boost') meter.parentElement.classList.toggle('cl-boost-active', Boolean(data.boosting));
      }
    }

    function ride(i = selected) {
      selected = i;
      issue = '';
      dialog = null;
      root.classList.remove('cl-hide-hud');
      mode = 'ride';
      previousHud = {};
      sound?.scene('ride');
      render();
    }

    function pause(on) {
      if (!['ride', 'pause'].includes(mode)) return;
      dialog = null;
      mode = on ? 'pause' : 'ride';
      sound?.scene(on ? 'pause' : 'ride');
      render({focusDialog: on});
    }

    function finish(info) {
      result = info;
      record = false;
      const run = runIndex();
      if (run && Number.isFinite(info.time) && info.time > 0) {
        const key = recordKey(run);
        if (!records[key] || records[key].time > info.time) {
          records[key] = {time: info.time, score: info.score ?? 0};
          save('records', records);
          record = true;
        }
      }
      mode = 'result';
      dialog = null;
      sound?.scene('result');
      sound?.effect('finish');
      render({focusDialog: true});
    }

    function menu() {
      mode = 'map';
      dialog = null;
      issue = '';
      sound?.scene('map');
      render();
    }

    function loading(message) {
      mode = 'loading';
      dialog = null;
      loadingText = message;
      render({focusDialog: true});
    }

    function error(message) {
      mode = 'error';
      dialog = null;
      issue = message || 'Impossible de charger la piste.';
      render({focusDialog: true});
    }

    function togglePause(on) {
      api.pause?.(on);
      if (mode !== (on ? 'pause' : 'ride')) pause(on);
    }

    function play() {
      if (!runIndex()) return;
      if (!api.play) return error('Le moteur de jeu est indisponible.');
      loading('Préparation de la piste…');
      Promise.resolve().then(() => api.play(selected)).catch(err => error(err?.message));
    }

    root.addEventListener('change', event => {
      const name = event.target.dataset.filter;
      if (!name) return;
      if (name === 'sector') sector = event.target.value;
      if (name === 'difficulty') difficulty = event.target.value;
      render({focus: '[data-filter="' + name + '"]'});
    });

    root.addEventListener('click', event => {
      const action = event.target.closest('button[data-cl]')?.dataset.cl;
      if (!action) return;
      sound?.unlock();
      if (action.startsWith('weather-')) {
        sky = action.slice(8);
        api.weather?.(sky);
        save('weather', sky);
        render({keepScroll: true, focus: '[data-cl="' + action + '"]'});
        return;
      }
      if (action.startsWith('route-')) return select(Number(action.slice(6)), true);
      if (action.startsWith('lift-')) return api.lift?.(Number(action.slice(5)));
      if (action === 'tour') return api.tour(liftId);
      if (action === 'stop-tour') return api.leave();
      if (action.startsWith('link-')) return api.leave(Number(action.slice(5)));
      if (action === 'back-runs') {
        tab='runs';panel='catalog';liftId=null;
        render();api.resetView();return;
      }
      if (action === 'recenter') return api.resetView?.();
      if (action.startsWith('visit-')) {
        const name = places()[Number(action.slice(6))];
        if (name) return api.village?.(name);
      }
      if (action === 'village') return api.village?.();
      if (action === 'flight') return api.flight?.();
      if (action === 'flight-slow') return api.airMove?.('ArrowDown');
      if (action === 'flight-fast') return api.airMove?.('ArrowUp');
      if (action === 'audio') {
        audible = !audible;
        sound?.enabled(audible);
        save('audio', audible);
        render({keepScroll: true, focus: '[data-cl="audio"]'});
      } else if (action === 'catalog') {
        panel = panel === 'catalog' ? 'closed' : 'catalog';
        render({focus: panel === 'catalog' ? '.cl-catalog-head [aria-pressed="true"]' : '.cl-launch [data-cl="catalog"]'});
      } else if (action === 'catalog-lifts' || action === 'catalog-runs') {
        tab = action.slice(8);
        render({focus: '[data-cl="' + action + '"]'});
      } else if (action === 'play') {
        play();
      } else if (action === 'pause') {
        togglePause(true);
      } else if (action === 'resume') {
        togglePause(false);
      } else if (action === 'home') {
        if (api.home) api.home();
        if (mode !== 'map') menu();
      } else if (action === 'help') {
        prior = mode;
        dialog = 'help';
        render({focusDialog: true});
      } else if (action === 'close') {
        closeDialog();
      }
    });

    function closeDialog() {
      if (!dialog) return;
      dialog = null;
      const focus = prior === 'pause' ? '.cl-dialog [data-cl="help"]' : '.cl-footer [data-cl="help"]';
      render({focus});
      prior = null;
    }

    function handleKey(event) {
      if (event.key === 'Escape') {
        if (dialog) {
          event.preventDefault();
          event.stopImmediatePropagation();
          closeDialog();
        } else if (mode === 'map' && panel === 'catalog') {
          event.preventDefault();
          panel = 'closed';
          render({focus: '[data-cl="catalog"]'});
        } else if (!api.handlesEscape && ['ride', 'pause'].includes(mode)) {
          event.preventDefault();
          togglePause(mode === 'ride');
        }
      }
      const box = root.querySelector('.cl-dialog');
      if (event.key !== 'Tab' || !box) return;
      const buttons = [...box.querySelectorAll('button:not(:disabled),a')];
      const first = buttons[0];
      const last = buttons.at(-1);
      const active = document.activeElement;
      if (first && ((event.shiftKey && (active === first || active === box)) || (!event.shiftKey && active === last))) {
        event.preventDefault();
        (event.shiftKey ? last : first).focus();
      } else if (!buttons.length) event.preventDefault();
    }

    function unlockOnPress(event) {
      if (event.isTrusted && event.pointerType !== 'touch') sound?.unlock();
    }
    document.addEventListener('pointerdown', unlockOnPress, {once: true});
    document.addEventListener('keydown', handleKey, true);
    sound?.enabled(audible);
    sound?.scene('map');
    api.weather?.(sky);
    render();
    return {
      select, hud, pause, finish, menu, ride, error, loading, focusLift, tour, showPlace,
      refresh() { if (mode === 'map' && !dialog) render({keepScroll: true}); },
      toggleHud() { return root.classList.toggle('cl-hide-hud'); },
      destroy() {
        document.removeEventListener('pointerdown', unlockOnPress);
        document.removeEventListener('keydown', handleKey, true);
        root.replaceChildren();
      }
    };
  }

  global.mountHilaire = mount;
})(window);
