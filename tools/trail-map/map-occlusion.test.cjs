const assert = require('node:assert/strict');
const { readFileSync } = require('node:fs');
const { resolve } = require('node:path');
const { test } = require('node:test');
const vm = require('node:vm');
const T = require('../../plan/lib/three.min.js');

test('terrain hides route labels, dots, and picking until the view rotates around it', () => {
  const width = 800, height = 600;
  const context = {
    window: {}, Course: {clamp: T.MathUtils.clamp},
    innerWidth: width, innerHeight: height, devicePixelRatio: 1,
    addEventListener() {},
  };
  for (const file of ['map-ink.js', 'map.js']) {
    vm.runInNewContext(readFileSync(resolve(__dirname, '../../plan/js', file), 'utf8'), context);
  }
  const camera = new T.PerspectiveCamera(54, width / height, .1, 100);
  const ridge = new T.Mesh(new T.BoxGeometry(8, 8, 1), new T.MeshBasicMaterial());
  ridge.position.set(0, 3, 2);
  ridge.updateMatrixWorld();
  const ink = context.window.mapInk(T, camera, [ridge]);
  const labels = [], dots = [], picks = [];
  const ctx = new Proxy({
    measureText: text => ({width: text.length * 8}),
    fillText: text => labels.push(text), arc: (...args) => dots.push(args),
  }, {get: (object, key) => object[key] || (() => {})});
  const surface = {style: {}, setPointerCapture() {}};
  const canvas = {getContext: () => ctx};
  const nodes = [-1, 0, 1].map(x => ({x, z: -2, h: 0}));
  const geo = {at: () => 0, runs: [{name: 'Behind the ridge', nodes, difficulty: 'red'}],
    lifts: [], station: {places: {}}};
  const map = context.window.skiMap(T, geo, canvas, surface, camera,
    {selected: 0, pick: i => picks.push(i)}, ink, geo.at);
  function project(x, y, z) {
    const p = new T.Vector3(x, y, z).project(camera);
    return [(p.x + 1) * width / 2, (1 - p.y) * height / 2, p.z];
  }
  function click(p) {
    const event = {clientX: p[0], clientY: p[1], pointerId: 1, pointerType: 'mouse', button: 0};
    surface.onpointerdown(event);
    surface.onpointerup({...event, type: 'pointerup'});
  }
  for (const [z, visible] of [[12, false], [-12, true], [12, false]]) {
    camera.position.set(0, 4, z);camera.lookAt(0, 1, -2);
    camera.setViewOffset(width, height, -60, 12, width, height);
    camera.updateMatrixWorld();
    labels.length = dots.length = picks.length = 0;
    map.draw(0);
    assert.equal(ink.visible(project(0, 1, -2)), visible);
    assert.equal(labels.includes('Behind the ridge'), visible, 'label follows terrain visibility');
    assert.equal(dots.length > 0, visible, 'endpoints and animated marker follow terrain visibility');
    click(project(0, 1, -2));
    assert.equal(picks.length > 0, visible, 'hidden routes cannot be picked');
  }
  ink.begin(width, height);
  assert.equal(ink.visible([400, 300, -2]), false, 'before the near plane');
  assert.equal(ink.visible([400, 300, 2]), false, 'beyond the far plane');
});
