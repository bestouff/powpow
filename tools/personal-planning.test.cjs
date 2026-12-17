const assert = require('node:assert/strict');
const { readFileSync } = require('node:fs');
const { resolve } = require('node:path');
const { test } = require('node:test');
const vm = require('node:vm');

function classes() {
  const values = new Set();
  return {toggle: (name, on) => on ? values.add(name) : values.delete(name), contains: name => values.has(name)};
}

test('personal planning uses server totals, prevents overlapping saves, and rolls back failures', async () => {
  const controls = [], shifts = [], notifications = [], requests = [];
  const person = {dataset: {confirmChanges: 'false'}};
  const cell = {dataset: {quantity: '3', minimalQuantity: '2'}, classList: classes(),
    querySelectorAll: selector => selector === '.pcal-presence-cb' ? controls : shifts};
  for (const half of ['first', 'second']) {
    const filled = {textContent: '0'};
    const count = {classList: classes(), querySelector: () => filled};
    shifts.push({dataset: {half}, classList: classes(), querySelector: () => count});
    controls.push({dataset: {half, need: 'need-id', staff: 'staff-id'}, checked: false, disabled: false,
      closest: () => cell, addEventListener(event, handler) { this.change = handler; }});
  }
  let answer, confirm = true;
  const context = {
    document: {
      addEventListener() {}, querySelector: () => null,
      getElementById: id => id === 'person-data' ? person : null,
      querySelectorAll: selector => selector === '.pcal-presence-cb' ? controls : [],
    },
    console: {error() {}}, confirm: () => confirm,
    fetch: async (url, options) => { requests.push({url, payload: JSON.parse(options.body)}); return answer; },
  };
  vm.createContext(context);
  vm.runInContext(readFileSync(resolve(__dirname, '../static/powpow.js'), 'utf8'), context);
  context.showNotification = message => notifications.push(message);
  context.initPersonalCalendar('/powpow');
  const count = index => shifts[index].querySelector().querySelector().textContent;
  const success = data => ({ok: true, json: async () => data});
  let resolveSave;
  answer = new Promise(resolve => { resolveSave = resolve; });
  controls[0].checked = true;
  const saving = controls[0].change();
  assert(controls.every(control => control.disabled), 'both halves must wait for the pending save');
  resolveSave(success({first_half: true, second_half: false, filled_first: 2, filled_second: 3,
    first_title: 'Inscrits :\nAlice Member\nTest Member', second_title: 'Inscrits :\nAlice Member\nBasile Member\nChloé Member'}));
  await saving;
  assert.equal(count(0), 2, 'server total includes other volunteers');
  assert.equal(count(1), 3, 'the other half also refreshes');
  assert.equal(shifts[0].title, 'Inscrits :\nAlice Member\nTest Member');
  assert.equal(shifts[1].title, 'Inscrits :\nAlice Member\nBasile Member\nChloé Member');
  assert(shifts[0].classList.contains('cal-warning'));
  assert(shifts[1].classList.contains('cal-complete'));
  assert(cell.classList.contains('pcal-active'));
  assert(controls.every(control => !control.disabled));
  assert.equal(requests[0].url, '/powpow/api/calendar/toggle');
  assert.deepEqual(requests[0].payload, {needs_id: 'need-id', staff_id: 'staff-id', half: 'first', value: true});

  answer = success({first_half: false, second_half: false, filled_first: 1, filled_second: 4,
    first_title: 'Inscrits :\nAlice Member', second_title: 'Inscrits :\nAlice Member\nBasile Member\nChloé Member\nDavid Member'});
  controls[0].checked = false;
  await controls[0].change();
  assert.equal(count(0), 1);
  assert.equal(count(1), 4, 'overstaffing must not be capped at the target');
  assert.equal(shifts[0].title, 'Inscrits :\nAlice Member', 'unregistering also removes the volunteer from the tooltip');
  const secondTitle = shifts[1].title;
  assert(shifts[0].classList.contains('cal-danger'));
  assert(!shifts[0].classList.contains('cal-warning'));
  assert(!cell.classList.contains('pcal-active'));

  answer = {ok: false, json: async () => ({error: 'Créneau déjà occupé'})};
  controls[1].checked = true;
  await controls[1].change();
  assert.equal(controls[1].checked, false);
  assert.equal(count(1), 4, 'a rejected presence must not alter totals');
  assert.equal(shifts[1].title, secondTitle, 'a rejected presence must not alter the tooltip');
  assert(controls.every(control => !control.disabled));
  assert.deepEqual(notifications, ['Erreur: Créneau déjà occupé']);

  person.dataset.confirmChanges = 'true';confirm = false;
  const before = requests.length;
  controls[0].checked = true;
  await controls[0].change();
  assert.equal(controls[0].checked, false);
  assert.equal(requests.length, before, 'canceling another member’s change must not send a request');
});
