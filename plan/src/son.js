(function (global) {
  'use strict';

  // Partitions originales. Les degrés sont chromatiques et relatifs à la fondamentale.
  const songs = [
    {
      title: 'Neige sur les Petites Roches', bpm: 111, root: 62, leadSound: 'felt',
      chords: [[0, 4, 7, 11], [-3, 0, 4, 7], [5, 9, 12, 16], [7, 11, 14, 16]],
      lead: [
        [16, -1, 21, 19, -1, 16, -1, 14], [12, 16, -1, 19, 16, -1, 12, -1],
        [17, -1, 21, 24, 21, -1, 19, 17], [23, -1, 21, -1, 14, 16, 11, -1],
        [16, 19, 24, -1, 26, 23, 21, -1], [19, -1, 16, 19, -1, 16, 14, 12],
        [17, 21, -1, 24, 28, -1, 24, 21], [23, 21, 16, -1, 14, -1, 11, -1]
      ],
      swing: .042, drive: .69
    },
    {
      title: 'Carres aux Gaudes', bpm: 143, root: 53, leadSound: 'cascade',
      chords: [[0, 3, 7, 12], [3, 7, 10, 15], [-2, 2, 5, 10], [5, 8, 12, 17]],
      lead: [
        [19, -1, 15, 17, -1, 12, 15, 22], [15, 19, 22, -1, 26, 22, 24, -1],
        [17, -1, 26, 22, 24, 19, -1, 14], [17, 20, -1, 24, 17, -1, 15, 17],
        [24, 22, 19, -1, 27, -1, 26, 27], [31, -1, 29, 26, 22, -1, 19, -1],
        [22, -1, 17, 19, 22, 26, 29, -1], [29, 24, 20, -1, 17, -1, 12, -1]
      ],
      swing: .016, drive: .98
    },
    {
      title: 'Au-dessus du Grésivaudan', bpm: 154, root: 52, leadSound: 'reeds',
      chords: [[0, 4, 7, 14], [2, 6, 9, 14], [-1, 2, 7, 13], [4, 7, 11, 16]],
      lead: [
        [12, 16, 21, 23, -1, 21, -1, 19], [14, -1, 18, 21, 26, -1, 21, 18],
        [14, 19, 23, -1, 25, 23, 19, -1], [16, 19, -1, 23, 28, 26, -1, 23],
        [24, 28, 31, 33, -1, 31, 28, -1], [26, -1, 30, 33, -1, 30, 26, 23],
        [23, 19, 25, -1, 26, 25, 23, 19], [16, -1, 23, 31, -1, 30, 28, -1]
      ],
      swing: .01, drive: .93
    }
  ];
  const clamp = (x, a, b) => Math.min(b, Math.max(a, x));
  const hz = midi => 440 * 2 ** ((midi - 69) / 12);
  let ctx, main, music, sfx, breeze, breezeFilter, octaveNoise, reeds;
  let active = true;
  let atmosphere = 'map';
  let tune = songs[0];
  let rotation = 0;
  let lastRide = false;
  let timer = 0;
  let count = 0;
  let date = 0;

  function audioNode(volume, target) {
    const node = ctx.createGain();
    node.gain.value = volume;
    node.connect(target);
    return node;
  }

  function build() {
    const Audio = global.AudioContext || global.webkitAudioContext;
    if (!Audio) return;
    ctx = new Audio();
    main = audioNode(active ? .75 : 0, ctx.destination);
    const dynamics = ctx.createDynamicsCompressor();
    dynamics.threshold.value = -20;
    dynamics.ratio.value = 3.2;
    dynamics.connect(main);
    music = audioNode(1, dynamics);
    sfx = audioNode(.75, dynamics);
    octaveNoise = ctx.createBuffer(1, ctx.sampleRate, ctx.sampleRate);
    const noiseSamples = octaveNoise.getChannelData(0);
    for (let i = 0; i < noiseSamples.length; i++) noiseSamples[i] = Math.random() * 2 - 1;

    const harmonics = new Float32Array([0, .79, .58, .48, .23, .29, .20, .097, .087, .035, .028, .019, .01]);
    reeds = ctx.createPeriodicWave(new Float32Array(harmonics.length), harmonics);
    breeze = audioNode(0, sfx);
    breezeFilter = ctx.createBiquadFilter();
    breezeFilter.type = 'lowpass';
    breezeFilter.frequency.value = 690;
    breezeFilter.Q.value = .2;
    breezeFilter.connect(breeze);
    const wind = ctx.createBufferSource();
    wind.buffer = octaveNoise;
    wind.loop = true;
    wind.connect(breezeFilter);
    wind.start();
  }

  function setTarget(node, value, dt = .06) {
    node.cancelScheduledValues(ctx.currentTime);
    node.setTargetAtTime(value, ctx.currentTime, dt);
  }

  function unlock() {
    if (!ctx) build();
    if (!ctx) return;
    if (ctx.state !== 'running') ctx.resume().catch(() => {});
    if (!timer) {
      date = ctx.currentTime + .055;
      timer = global.setInterval(schedule, 26);
    }
  }

  function enabled(on) {
    active = Boolean(on);
    if (!ctx) return;
    setTarget(main.gain, active ? .75 : 0, .035);
    if (!active && timer) {
      global.clearInterval(timer);
      timer = 0;
    }
    if (active && !timer) unlock();
  }

  function filter(type, frequency, target, q = .45) {
    const eq = ctx.createBiquadFilter();
    eq.type = type;
    eq.frequency.value = frequency;
    eq.Q.value = q;
    eq.connect(target);
    return eq;
  }

  function envelope(target, t, attack, hold, decay, volume) {
    const gain = audioNode(0, target);
    gain.gain.value = .00001;
    gain.gain.setValueAtTime(.00001, t);
    gain.gain.linearRampToValueAtTime(volume, t + attack);
    gain.gain.setValueAtTime(volume, t + attack + hold);
    gain.gain.exponentialRampToValueAtTime(.00001, t + attack + hold + decay);
    return gain;
  }

  function wave(t, frequency, destination, stop, type = 'sine', detune = 0) {
    const oscillator = ctx.createOscillator();
    if (type === 'reeds') oscillator.setPeriodicWave(reeds);
    else oscillator.type = type;
    oscillator.frequency.value = frequency;
    oscillator.detune.value = detune;
    oscillator.connect(destination);
    oscillator.start(t);
    oscillator.stop(t + stop);
    return oscillator;
  }

  function noise(t, duration, level, cutoff, target, type = 'highpass') {
    const gate = envelope(target, t, .002, .004, duration, level);
    const band = filter(type, cutoff, gate);
    const sample = ctx.createBufferSource();
    sample.buffer = octaveNoise;
    sample.connect(band);
    sample.start(t, Math.random() * .52);
    sample.stop(t + duration + .012);
    sample.onended = () => { band.disconnect(); gate.disconnect(); };
  }

  function kick(t, volume) {
    const life = .22;
    const gain = envelope(music, t, .005, .006, .205, volume);
    const oscillator = wave(t, 121, gain, life);
    oscillator.frequency.setValueAtTime(130, t);
    oscillator.frequency.exponentialRampToValueAtTime(43, t + .096);
    oscillator.onended = () => gain.disconnect();
    noise(t, .019, .061 * volume, 1880, music);
  }

  function clap(t, volume) {
    for (const [delay, dur, level] of [[0, .024, .67], [.013, .023, .70], [.029, .15, .66]]) {
      noise(t + delay, dur, level * volume, 1690, music, 'bandpass');
    }
    noise(t, .055, volume * .33, 4700, music);
  }

  function bass(t, note, length, volume) {
    const eq = filter('lowpass', 470, music);
    const gain = envelope(eq, t, .012, length * .53, length * .43, volume);
    const oscillator = wave(t, hz(note), gain, length + .04, 'triangle');
    wave(t, hz(note) * 2, gain, length + .035, 'sawtooth', 3);
    eq.frequency.setValueAtTime(720, t);
    eq.frequency.exponentialRampToValueAtTime(163, t + length);
    oscillator.onended = () => { eq.disconnect(); gain.disconnect(); };
  }

  function accordion(t, note, len, volume, pan = 0, echo = false) {
    const stereo = ctx.createStereoPanner();
    stereo.pan.value = pan;
    stereo.connect(music);
    const body = filter('lowpass', 3100, stereo, .57);
    const attack = .015 + (len > .22 ? .009 : 0);
    const gain = envelope(body, t, attack, len * .69, .109, volume);
    const life = len + .14;
    const osc = wave(t, hz(note), gain, life, 'reeds', 4);
    wave(t, hz(note), gain, life, 'reeds', -8);
    osc.onended = () => { gain.disconnect(); body.disconnect(); stereo.disconnect(); };
    if (echo) accordion(t + .2, note, len * .56, volume * .125, -pan);
  }

  function bell(t, note, volume, target = music) {
    const base = hz(note);
    for (const [ratio, dur, partial] of [[1, .53, 1], [2.007, .30, .68], [2.888, .18, .4], [4.212, .10, .25]]) {
      const gain = envelope(target, t, .005, .007, dur, volume * partial);
      const osc = wave(t, base * ratio, gain, dur + .03);
      osc.onended = () => gain.disconnect();
    }
  }

  function melody(t, note, length, volume, instrument, echo) {
    if (instrument === 'reeds') return accordion(t, note, length, volume, .18, echo);
    if (instrument === 'felt') return bell(t, note - 12, volume * .68);
    const stereo = ctx.createStereoPanner();
    stereo.pan.value = .16;
    stereo.connect(music);
    const tone = filter('lowpass', 2950, stereo, .99);
    tone.frequency.setValueAtTime(3840, t);
    tone.frequency.exponentialRampToValueAtTime(760, t + length + .05);
    const gain = envelope(tone, t, .021, length * .64, .157, volume * .64);
    const osc = wave(t, hz(note), gain, length + .18, 'triangle', -8);
    wave(t, hz(note), gain, length + .18, 'sawtooth', 5);
    osc.onended = () => { gain.disconnect(); tone.disconnect(); stereo.disconnect(); };
    if (echo) bell(t + .2, note, volume * .12);
  }

  function makeBeat(t, step, track) {
    const beat = step % 16;
    const measure = Math.floor(step / 16);
    const phrase = measure % 16;
    const chord = track.chords[measure % track.chords.length];
    const ride = atmosphere === 'ride';
    const flight = atmosphere === 'flight';
    const breakBeat = ride && phrase === 7 && beat > 7;
    const buildup = ride && phrase === 15 && beat > 7;
    const legato = 60 / track.bpm * .42;
    const dynamics = track.drive * (ride ? 1 : flight ? .52 : .79);
    const mainBeat = beat % 4 === 0;
    if (mainBeat && !flight && !breakBeat && !buildup) kick(t, .46 * dynamics);
    if (!flight && (beat % 8 === 4 || (buildup && beat % 2 === 0))) clap(t, dynamics * (buildup ? .12 : .21));
    if (beat % 2 === 0 || (ride && phrase >= 8)) {
      noise(t, beat % 4 === 2 ? .11 : .024, (beat % 4 === 2 ? .085 : .039) * dynamics, 6400, music);
    }
    if (beat % 4 === 2 || (ride && beat === 15 && phrase % 4 > 1)) {
      bass(t, track.root - 24 + chord[0] + (beat === 14 && phrase % 2 === 1 ? 12 : 0), legato, .13 * dynamics);
    }
    if ((beat === 2 || beat === 10) && !breakBeat) {
      for (let i = 0; i < chord.length; i++) {
        accordion(t + .009 * i, track.root + chord[i], legato * .51, .025 * dynamics, -.52 + i * .15);
      }
    }
    const notes = track.lead[measure % track.lead.length];
    if (beat % 2 === 0 && !buildup) {
      const val = notes[beat / 2];
      if (val >= 0) {
        const force = beat === 0 ? 1.15 : beat === 8 ? 1.04 : .84;
        const held = notes[beat / 2 + 1] === -1;
        melody(t, track.root + val, legato * (held ? 1.63 : .79), .08 * force, track.leadSound, held);
        if (phrase >= 8 && (beat === 12 || beat === 6)) accordion(t, track.root + val - 12, legato, .027, -.43);
      }
    }
    if ((beat === 0 && phrase % 2 !== 0) || beat === 14 && phrase % 4 === 3) {
      bell(t, track.root + chord[1] + 24, .061);
    }
    if (ride && phrase % 4 === 3 && beat >= 12) noise(t, .018, .10, 2280, music, 'bandpass');
  }

  function schedule() {
    if (!ctx || !active || ctx.state !== 'running') return;
    const now = ctx.currentTime;
    if (date < now - .13) date = now + .028;
    while (date < now + .095) {
      if (atmosphere !== 'pause' && atmosphere !== 'result') {
        const swing = count % 2 ? tune.swing : 0;
        makeBeat(date + swing, count++, tune);
      }
      date += 15 / tune.bpm;
    }
  }

  function scene(next) {
    if (atmosphere === next) return;
    const resumed = atmosphere === 'pause' && next === 'ride';
    if (next === 'ride' && !resumed) {
      tune = songs[1 + rotation++ % (songs.length - 1)];
      lastRide = true;
    }
    if (next === 'map' || next === 'flight') {
      tune = songs[0];
      lastRide = false;
    }
    atmosphere = next;
    if (!resumed && next !== 'pause') count = 0;
    if (ctx) {
      if (next !== 'ride') glide(0);
      setTarget(music.gain, next === 'pause' || next === 'result' ? 0 : next === 'map' ? .64 : next === 'flight' ? .51 : .93);
    }
  }

  function glide(intensity, airborne = false) {
    if (!ctx) return;
    const v = atmosphere === 'ride' ? clamp(Number(intensity) || 0, 0, 1) : 0;
    const lift = airborne ? .24 : 1;
    setTarget(breeze.gain, Math.pow(v, 1.27) * lift * .092, .081);
    setTarget(breezeFilter.frequency, 410 + 2250 * v, .082);
  }

  function effect(name) {
    if (!ctx || !active || ctx.state !== 'running') return;
    const t = ctx.currentTime + .012;
    if (name === 'land') noise(t, .24, .19, 650, sfx, 'lowpass');
    if (name === 'jump') noise(t, .18, .16, 1300, sfx, 'lowpass');
    if (name === 'boost') noise(t, .32, .19, 3150, sfx, 'bandpass');
    if (name === 'crash') noise(t, .34, .18, 660, sfx, 'bandpass');
    if (name === 'gate') bell(t, 83, .067, sfx);
    if (name === 'trick') [76, 80, 83].forEach((n, i) => bell(t + .049 * i, n, .11, sfx));
    if (name === 'confirm' || name === 'finish') {
      if (atmosphere === 'result' && name === 'confirm') return;
      const notes = name === 'finish' ? [69, 76, 81, 83, 88] : [76, 81];
      notes.forEach((n, i) => bell(t + .087 * i, n, .13 - .018 * i, sfx));
    }
  }

  global.HilaireSound = {
    unlock, enabled, scene, glide, effect,
    title() { return lastRide ? tune.title : songs[0].title; }
  };
})(window);
