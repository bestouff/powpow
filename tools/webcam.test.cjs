const assert = require('node:assert/strict');
const { readFileSync } = require('node:fs');
const { resolve } = require('node:path');
const { test } = require('node:test');
const vm = require('node:vm');

const source = readFileSync(resolve(__dirname, '../static/powpow.js'), 'utf8');
const flush = () => new Promise(setImmediate);

function events() {
  const handlers = new Map();
  return {
    addEventListener(name, handler) {
      if (!handlers.has(name)) handlers.set(name, []);
      handlers.get(name).push(handler);
    },
    async emit(name) {
      await Promise.all((handlers.get(name) || []).map(handler => handler()));
    },
  };
}

function viewer(followLatest = true) {
  const requests = [], timers = [], button = {};
  const photo = {src: '/powpow/webcam/images/first.jpg', width: 640, height: 480};
  let caption;
  function makeCaption(text) {
    return {textContent: text, replaceWith(next) { caption = next; }};
  }
  caption = makeCaption('First timestamp and weather');
  const view = {querySelector: selector => ({
    '.webcam-photo': photo, '.webcam-caption': caption, '.webcam-fullscreen': button,
  })[selector] || null};
  const page = {
    dataset: {followLatest: String(followLatest), image: 'first.jpg', weatherRevision: 'first', camera: 'tkecole'},
    querySelector: selector => selector === '.webcam-view' ? view : view.querySelector(selector),
  };
  const document = Object.assign(events(), {
    hidden: false, fullscreenElement: null, fullscreenEnabled: false, activeElement: null,
    querySelectorAll: () => [], querySelector: () => null,
    getElementById: id => ({'webcam-page': page, 'webcam-date': events()})[id] || null,
    createElement(tag) {
      assert.equal(tag, 'template');
      let updated;
      return {
        set innerHTML(markup) {
          const frame = JSON.parse(markup);
          updated = {
            dataset: {image: frame.filename, weatherRevision: frame.weather},
            querySelector: selector => ({
              '.webcam-photo': {src: '/powpow/webcam/images/' + frame.filename},
              '.webcam-caption': makeCaption(frame.caption),
            })[selector] || null,
          };
        },
        content: {querySelector: () => updated},
      };
    },
  });
  const state = {
    frame: {filename: 'first.jpg', weather: 'first', caption: caption.textContent},
    decode: async () => {}, failSnapshot: false, reloads: 0,
  };
  const context = {
    document,
    window: {
      setInterval(callback) { timers.push(callback); },
      location: {reload() { state.reloads++; }},
    },
    fetch: async (url, options) => {
      requests.push({url, options});
      if (url.includes('/api/webcam/latest')) {
        return {ok: true, json: async () => ({image: {filename: state.frame.filename}, weather_revision: state.frame.weather})};
      }
      assert.equal(url, '/powpow/webcam?camera=tkecole');
      return {ok: !state.failSnapshot, text: async () => JSON.stringify(state.frame)};
    },
    Image: class {
      naturalWidth = 1280;
      naturalHeight = 720;
      decode() { return state.decode(); }
    },
  };
  vm.createContext(context);
  vm.runInContext(source, context);
  context.initWebcam('/powpow');
  return {
    page, photo, view, button, document, state, requests, timers,
    get caption() { return caption; },
    refresh: () => timers[0](),
    async fullscreen(enabled) {
      document.fullscreenElement = enabled ? view : null;
      await document.emit('fullscreenchange');
    },
  };
}

test('live fullscreen updates the photo, timestamp, and weather without closing the viewer', async () => {
  const ui = viewer();
  await ui.fullscreen(true);
  for (const filename of ['second.jpg', 'third.jpg']) {
    ui.state.frame = {filename, weather: filename, caption: 'Timestamp and weather for ' + filename};
    await ui.refresh();
    assert.equal(ui.photo.src, '/powpow/webcam/images/' + filename);
    assert.equal(ui.photo.width, 1280);
    assert.equal(ui.photo.height, 720);
    assert.equal(ui.caption.textContent, ui.state.frame.caption);
    assert.equal(ui.page.dataset.image, filename);
    assert.equal(ui.document.fullscreenElement, ui.view);
    assert.equal(ui.view.querySelector('.webcam-fullscreen'), ui.button);
    assert.equal(ui.state.reloads, 0);
  }
  const before = ui.requests.length;
  await ui.refresh();
  assert.equal(ui.requests.length, before + 1, 'unchanged frames only check the latest revision');
  ui.state.frame.weather = 'new weather';
  ui.state.frame.caption = 'Same photo with newer weather';
  await ui.refresh();
  assert.equal(ui.caption.textContent, ui.state.frame.caption);
  assert.equal(ui.page.dataset.weatherRevision, 'new weather');
  assert(ui.requests.every(request => request.options.cache === 'no-store'));
  assert(ui.requests.filter(request => request.url.includes('/api/')).every(request => request.url === '/powpow/api/webcam/latest?camera=tkecole'));
  await ui.fullscreen(false);
  assert.equal(ui.state.reloads, 1, 'leaving fullscreen refreshes the timeline and history');
});

test('archived photos stay fixed and live pages still reload outside fullscreen', async () => {
  const archive = viewer(false);
  await archive.fullscreen(true);
  assert.equal(archive.timers.length, 0);
  assert.equal(archive.requests.length, 0);
  const live = viewer();
  live.state.frame.filename = 'second.jpg';
  await live.refresh();
  assert.equal(live.state.reloads, 1);
  assert.equal(live.requests.length, 1);
});

test('slow and failed images preserve the displayed frame and retries do not overlap', async () => {
  const ui = viewer();
  await ui.fullscreen(true);
  ui.state.frame = {filename: 'second.jpg', weather: 'second', caption: 'Second timestamp and weather'};
  ui.state.failSnapshot = true;
  await ui.refresh();
  assert.equal(ui.page.dataset.image, 'first.jpg');
  ui.state.failSnapshot = false;
  ui.state.decode = async () => { throw Error('Image unavailable'); };
  await ui.refresh();
  assert.equal(ui.photo.src, '/powpow/webcam/images/first.jpg');
  let finish;
  ui.state.decode = () => new Promise(resolve => { finish = resolve; });
  const pending = ui.refresh();
  await flush();
  const before = ui.requests.length;
  await ui.refresh();
  assert.equal(ui.requests.length, before);
  assert.equal(ui.caption.textContent, 'First timestamp and weather');
  finish();
  await pending;
  assert.equal(ui.page.dataset.image, 'second.jpg');
  assert.equal(ui.state.reloads, 0);
});

test('leaving fullscreen during an image download reloads instead of applying a stale update', async () => {
  const ui = viewer();
  await ui.fullscreen(true);
  ui.state.frame.filename = 'second.jpg';
  let finish;
  ui.state.decode = () => new Promise(resolve => { finish = resolve; });
  const pending = ui.refresh();
  await flush();
  await ui.fullscreen(false);
  finish();
  await pending;
  assert.equal(ui.page.dataset.image, 'first.jpg');
  assert.equal(ui.state.reloads, 1);
});

test('a late response does not interrupt history selection or update a hidden tab', async () => {
  for (const pause of [ui => { ui.document.hidden = true; }, ui => { ui.document.activeElement = {closest: () => ({})}; }]) {
    const ui = viewer();
    await ui.fullscreen(true);
    ui.state.frame.filename = 'second.jpg';
    let finish;
    ui.state.decode = () => new Promise(resolve => { finish = resolve; });
    const pending = ui.refresh();
    await flush();
    pause(ui);
    finish();
    await pending;
    assert.equal(ui.page.dataset.image, 'first.jpg');
    assert.equal(ui.state.reloads, 0);
    const before = ui.requests.length;
    await ui.refresh();
    assert.equal(ui.requests.length, before);
  }
});
