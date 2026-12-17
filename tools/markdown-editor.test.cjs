const assert = require('node:assert/strict');
const { readFileSync } = require('node:fs');
const { resolve } = require('node:path');
const { test } = require('node:test');
const vm = require('node:vm');

class Element extends EventTarget {
  constructor(dataset = {}) {
    super();
    this.dataset = dataset;
    this.value = this.textContent = this.innerHTML = '';
    this.selectionStart = this.selectionEnd = 0;
    this.hidden = this.disabled = this.readOnly = false;
    this.children = [];
    this.attributes = {};
    const classes = new Set();
    this.classList = {
      add: name => classes.add(name),
      remove: name => classes.delete(name),
      contains: name => classes.has(name),
      toggle(name, on = !classes.has(name)) {
        if (on) classes.add(name); else classes.delete(name);
        return on;
      },
    };
  }
  focus() {}
  closest() { return null; }
  setAttribute(name, value) { this.attributes[name] = value; }
  removeAttribute(name) { delete this.attributes[name]; }
  append(...children) { this.children.push(...children); }
  querySelectorAll() { return this.children; }
  setSelectionRange(start, end) { this.selectionStart = start; this.selectionEnd = end; }
  setRangeText(text, start, end) {
    this.value = this.value.slice(0, start) + text + this.value.slice(end);
    this.setSelectionRange(start + text.length, start + text.length);
  }
  showModal() { this.open = true; }
  close() {
    if (!this.open) return;
    this.open = false;
    setImmediate(() => this.dispatchEvent(new Event('close')));
  }
}

const flush = () => new Promise(setImmediate);
const response = (data, status = 200) => ({
  ok: status < 400, status,
  headers: new Headers({ 'Content-Type': 'application/json' }),
  json: async () => data,
});

function editor(fetch, images = imageDialog()) {
  const selectors = [
    '.md-source', '.md-preview', '.md-status', '[data-md-upload]', '[data-md-files]',
    '[data-md-gallery]', '.md-gallery', '.md-gallery-grid', '.md-gallery-status',
    '[data-md-more]', '[data-md-close]', '.md-controls',
  ];
  const elements = Object.fromEntries(selectors.map(selector => [selector, new Element()]));
  const modes = ['write', 'preview'].map(mdMode => new Element({ mdMode }));
  const actions = ['bold', 'italic', 'heading', 'list', 'quote', 'link']
    .map(mdAction => new Element({ mdAction }));
  const root = images.root;
  root.querySelector = selector => selector === '.md-resize' ? images.dialog : elements[selector];
  root.querySelectorAll = selector => selector === '[data-md-mode]' ? modes : actions;
  const source = elements['.md-source'];
  source.form = new Element();
  const context = images.context;
  Object.assign(context, { fetch, AbortController, FormData });
  Object.assign(context.document, { addEventListener() {}, execCommand: () => false });
  elements['[data-md-more]'].querySelector = () => new Element();
  vm.runInContext(readFileSync(resolve(__dirname, '../static/markdown-editor.js'), 'utf8'), context);
  context.initMarkdownEditor(root, '/powpow');
  return { root, source, elements, modes, actions, images };
}

test('formatting preserves surrounding text and selects the editable link destination', () => {
  const { source, actions } = editor(() => { throw Error('unexpected network request'); });
  source.value = 'Bonjour la station';
  source.setSelectionRange(8, 10);
  actions[0].dispatchEvent(new Event('click'));
  assert.equal(source.value, 'Bonjour **la** station');
  assert.equal(source.value.slice(source.selectionStart, source.selectionEnd), 'la');
  actions[5].dispatchEvent(new Event('click'));
  assert.equal(source.value, 'Bonjour **[la](https://)** station');
  assert.equal(source.value.slice(source.selectionStart, source.selectionEnd), 'https://');
});

test('multi-file drops keep their insertion point, block premature saves, and report partial failures', async () => {
  let finishFirst;
  const requests = [];
  const { root, source, elements } = editor(async (url, options) => {
    requests.push({ url, file: options.body.get('image').name });
    if (requests.length === 1) return new Promise(resolve => { finishFirst = resolve; });
    return response({ error: 'Le fichier n’est pas une image reconnue.' }, 400);
  });
  source.value = 'avant\naprès';
  source.setSelectionRange(5, 5);
  const event = new Event('drop', { cancelable: true });
  event.dataTransfer = { files: [
    new File(['image'], 'piste[1]*.png', { type: 'image/png' }),
    new File(['text'], 'texte.txt', { type: 'text/plain' }),
  ] };
  assert.equal(root.dispatchEvent(event), false);
  assert.equal(source.readOnly, true);
  assert.equal(source.form.dispatchEvent(new Event('submit', { cancelable: true })), false);
  await flush();
  finishFirst(response({ url: '/content-images/image-id' }, 201));
  await flush();
  assert.equal(requests.length, 2);
  assert.equal(requests[0].url, '/powpow/api/markdown/images');
  assert.equal(source.value, 'avant\n\n![piste\\[1\\]\\*](</content-images/image-id>)\n\n\naprès');
  assert.equal(source.readOnly, false);
  assert.equal(root.dataset.busy, 'false');
  assert.equal(source.form.dispatchEvent(new Event('submit', { cancelable: true })), true);
  assert(elements['.md-status'].textContent.includes('texte.txt'));
  assert(elements['.md-status'].classList.contains('is-danger'));
});

test('a late preview response cannot replace a newer preview', async () => {
  const pending = [];
  const { source, modes, elements } = editor((url, options) => new Promise(resolve => {
    pending.push({ resolve, options });
  }));
  source.value = 'Premier texte';
  modes[1].dispatchEvent(new Event('click'));
  modes[0].dispatchEvent(new Event('click'));
  assert.equal(pending[0].options.signal.aborted, true);
  assert.equal(source.hidden, false);
  source.value = 'Deuxième texte';
  modes[1].dispatchEvent(new Event('click'));
  pending[1].resolve(response({ html: '<p>Deuxième texte</p>' }));
  await flush();
  pending[0].resolve(response({ html: '<p>Premier texte</p>' }));
  await flush();
  assert.equal(elements['.md-preview'].innerHTML, '<p>Deuxième texte</p>');
  assert.equal(elements['.md-preview'].attributes['aria-busy'], 'false');
  assert.equal(source.value, 'Deuxième texte');
});

test('email preview submits the unsaved subject and body and displays the rendered subject', async () => {
  const requests = [];
  const { root, source, modes, elements } = editor(async (url, options) => {
    requests.push({url, body: JSON.parse(options.body)});
    return response({subject: 'Bonjour Camille', html: '<p>Bienvenue Camille</p>'});
  });
  const subjectPreview = new Element();
  root.closest = () => ({dataset: {mailHook: 'membership_paid'}, elements: {subject: {value: 'Bonjour {{name}}'}}, querySelector: () => subjectPreview});
  source.value = 'Bienvenue {{name}}';
  modes[1].dispatchEvent(new Event('click'));
  await flush();
  assert.deepEqual(requests, [{url: '/powpow/api/mails/membership_paid/preview', body: {subject: 'Bonjour {{name}}', body: 'Bienvenue {{name}}'}}]);
  assert.equal(subjectPreview.textContent, 'Objet de l’aperçu : Bonjour Camille');
  assert.equal(elements['.md-preview'].innerHTML, '<p>Bienvenue Camille</p>');
});

const LIMIT = 1024 * 1024;
const imageFile = (size = LIMIT, name = 'neige.png') => new File([new Uint8Array(size)], name, { type: 'image/png' });
const jpeg = size => new Blob([new Uint8Array(size)], { type: 'image/jpeg' });

function imageDialog({ width = 3000, height = 2000, decode, encode = job => job.done(jpeg(180 * 1024)) } = {}) {
  const selectors = [
    '[data-md-dimension]', '[data-md-quality]', '.md-resize-dimensions', '.md-resize-quality',
    '.md-resize-preview', '.md-resize-size', '.md-resize-status', '[data-md-use-resized]',
    '[data-md-keep-original]', '[data-md-resize-cancel]', '[data-md-resize-zoom]', '.md-resize-original',
  ];
  const elements = Object.fromEntries(selectors.map(selector => [selector, new Element()]));
  const dialog = new Element();
  dialog.querySelector = selector => elements[selector];
  const image = new Element();
  elements['.md-resize-preview'].querySelector = () => image;
  const root = new Element({ imagePromptBytes: String(LIMIT / 2), imageMaxBytes: String(LIMIT) });
  root.querySelector = () => dialog;
  const bitmap = { width, height, closed: false, close() { this.closed = true; } };
  const jobs = [], urls = new Map(), revoked = [], timers = new Map();
  let nextTimer = 0, nextUrl = 0;
  const context = {
    Event, File,
    setTimeout(callback) { timers.set(++nextTimer, callback); return nextTimer; },
    clearTimeout(id) { timers.delete(id); },
    createImageBitmap: decode || (async () => bitmap),
    URL: {
      createObjectURL(blob) { const url = 'blob:' + ++nextUrl; urls.set(url, blob); return url; },
      revokeObjectURL(url) { revoked.push(url); urls.delete(url); },
    },
    document: {
      createElement(tag) {
        if (tag !== 'canvas') return new Element();
        return {
          getContext: () => ({ fillRect() {}, drawImage() {} }),
          toBlob(done, type, quality) {
            const job = { done, type, quality, width: this.width, height: this.height };
            jobs.push(job);
            encode(job);
          },
        };
      },
    },
  };
  vm.createContext(context);
  vm.runInContext(readFileSync(resolve(__dirname, '../static/markdown-images.js'), 'utf8'), context);
  return {
    root, dialog, elements, image, bitmap, jobs, urls, revoked, context,
    prepare: file => context.prepareMarkdownImage(root, file),
    click: selector => elements[selector].dispatchEvent(new Event('click')),
    change(selector, value) {
      elements[selector].value = String(value);
      elements[selector].dispatchEvent(new Event('input'));
    },
    render() { const queued = [...timers.values()]; timers.clear(); queued.forEach(callback => callback()); },
  };
}

test('prompt starts at 512 KiB, with a 1600px JPEG default and the actual encoded size', async () => {
  const ui = imageDialog();
  const small = imageFile(LIMIT / 2 - 1);
  assert.equal(await ui.prepare(small), small);
  assert.equal(ui.dialog.open, undefined);
  const result = ui.prepare(imageFile(LIMIT / 2));
  await flush();
  assert.equal(ui.dialog.open, true);
  assert.equal(ui.jobs[0].width, 1600);
  assert.equal(ui.jobs[0].height, 1067);
  assert.equal(ui.jobs[0].quality, 0.82);
  assert.equal(ui.jobs[0].type, 'image/jpeg');
  assert.match(ui.elements['.md-resize-size'].textContent, /180 Ko/);
  ui.click('[data-md-use-resized]');
  const file = await result;
  assert.equal(file.name, 'neige.jpg');
  assert.equal(file.type, 'image/jpeg');
  assert.equal(file.size, 180 * 1024);
  assert(ui.bitmap.closed);
  assert.equal(ui.urls.size, 0);
});

test('original retention stops at 1 MiB and small dimensions never upscale', async () => {
  for (const size of [LIMIT - 1, LIMIT]) {
    const ui = imageDialog({ width: 80, height: 40 });
    const file = imageFile(size);
    const result = ui.prepare(file);
    await flush();
    assert.equal(ui.jobs[0].width, 80);
    assert.equal(ui.jobs[0].height, 40);
    assert.equal(ui.elements['[data-md-keep-original]'].disabled, size === LIMIT);
    ui.click('[data-md-keep-original]');
    if (size === LIMIT) {
      assert.equal(ui.dialog.open, true);
      ui.click('[data-md-resize-cancel]');
      assert.equal(await result, null);
    } else assert.equal(await result, file);
  }
});

test('oversized defaults shrink further, and sliders block results at the strict limit', async () => {
  const ui = imageDialog({ encode: job => job.done(jpeg(job.width > 1300 || job.quality > 0.9 ? LIMIT : 240 * 1024)) });
  const result = ui.prepare(imageFile());
  await flush();
  assert.equal(ui.jobs.length, 2);
  assert.equal(ui.jobs[1].width, 1280);
  ui.change('[data-md-quality]', 95);
  assert(ui.elements['[data-md-use-resized]'].disabled);
  ui.render();
  await flush();
  assert.match(ui.elements['.md-resize-size'].textContent, /1 Mo/);
  ui.click('[data-md-use-resized]');
  assert.equal(ui.dialog.open, true);
  ui.change('[data-md-dimension]', 900);
  ui.change('[data-md-quality]', 60);
  ui.render();
  await flush();
  assert.equal(ui.jobs.at(-1).width, 900);
  assert.equal(ui.jobs.at(-1).height, 600);
  assert.equal(ui.jobs.at(-1).quality, 0.6);
  assert.equal(ui.elements['[data-md-use-resized]'].disabled, false);
  ui.click('[data-md-use-resized]');
  assert.equal((await result).size, 240 * 1024);
});

test('late encodes cannot replace the selected quality or revive a cancelled dialog', async () => {
  const ui = imageDialog({ encode() {} });
  const result = ui.prepare(imageFile());
  await flush();
  ui.jobs[0].done(jpeg(300 * 1024));
  await flush();
  ui.change('[data-md-quality]', 70);
  ui.render();
  ui.change('[data-md-quality]', 50);
  ui.render();
  ui.jobs[2].done(jpeg(100 * 1024));
  await flush();
  const latestUrl = ui.image.src;
  ui.jobs[1].done(jpeg(200 * 1024));
  await flush();
  assert.equal(ui.image.src, latestUrl);
  assert.match(ui.elements['.md-resize-size'].textContent, /100 Ko/);
  ui.change('[data-md-quality]', 40);
  ui.render();
  ui.click('[data-md-resize-cancel]');
  assert.equal(await result, null);
  ui.jobs[3].done(jpeg(80 * 1024));
  await flush();
  assert.equal(ui.urls.size, 0);
  assert(ui.bitmap.closed);
  assert.equal(ui.dialog.open, false);
});

test('cancellation during decoding releases the eventual bitmap without encoding', async () => {
  let decoded;
  const ui = imageDialog({ decode: () => new Promise(resolve => { decoded = resolve; }) });
  const result = ui.prepare(imageFile());
  ui.dialog.dispatchEvent(new Event('cancel', { cancelable: true }));
  assert.equal(await result, null);
  decoded(ui.bitmap);
  await flush();
  assert(ui.bitmap.closed);
  assert.equal(ui.jobs.length, 0);
});

test('decode and encode failures keep oversized images unsendable and allow skipping', async () => {
  for (const options of [{ decode: async () => { throw Error('bad image'); } }, { encode: job => job.done(null) }]) {
    const ui = imageDialog(options);
    const result = ui.prepare(imageFile());
    await flush();
    assert.match(ui.elements['.md-resize-status'].textContent, /Impossible/);
    assert(ui.elements['[data-md-use-resized]'].disabled);
    assert(ui.elements['[data-md-keep-original]'].disabled);
    ui.click('[data-md-resize-cancel]');
    assert.equal(await result, null);
  }
});

test('skipping the first large drop still prompts for the second and sends only the chosen JPEG', async () => {
  const requests = [];
  const { root, source, images } = editor(async (url, options) => {
    requests.push(options.body.get('image'));
    return response({ url: '/content-images/resized' }, 201);
  });
  const drop = new Event('drop', { cancelable: true });
  drop.dataTransfer = { files: [imageFile(), imageFile(LIMIT, 'deux.png')] };
  root.dispatchEvent(drop);
  await flush();
  assert.equal(requests.length, 0);
  images.click('[data-md-resize-cancel]');
  await flush();
  assert.equal(images.dialog.open, true, 'the previous close event must not skip the next image');
  assert(source.readOnly);
  images.click('[data-md-use-resized]');
  await flush();
  assert.equal(requests.length, 1);
  assert.equal(requests[0].type, 'image/jpeg');
  assert.equal(requests[0].name, 'deux.jpg');
  assert.equal(source.value, '![deux](</content-images/resized>)\n\n');
  assert.equal(source.readOnly, false);
});

test('large gallery photos use the same local resizing before upload', async () => {
  const requests = [];
  const { elements, source, images } = editor(async (url, options) => {
    requests.push(url);
    if (url.endsWith('?offset=0')) return response({ photos: [{ id: 'large', size: LIMIT, url: '/powpow/photos/large', caption: 'La station' }], has_more: false });
    if (url === '/powpow/photos/large') return { ok: true, blob: async () => imageFile() };
    assert.equal(options.body.get('image').type, 'image/jpeg');
    return response({ url: '/content-images/copy' }, 201);
  });
  elements['[data-md-gallery]'].dispatchEvent(new Event('click'));
  await flush();
  elements['.md-gallery-grid'].children[0].dispatchEvent(new Event('click'));
  await flush();
  assert.equal(images.dialog.open, true);
  images.click('[data-md-use-resized]');
  await flush();
  assert.deepEqual(requests, ['/powpow/api/markdown/gallery?offset=0', '/powpow/photos/large', '/powpow/api/markdown/images']);
  assert.equal(source.value, '![La station](</content-images/copy>)\n\n');
});
