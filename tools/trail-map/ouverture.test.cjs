const assert = require("node:assert/strict");
const { readFileSync } = require("node:fs");
const { resolve } = require("node:path");
const { test } = require("node:test");
const vm = require("node:vm");

test("the game follows PowPow difficulty changes, names, and deployment prefixes", async () => {
  let list = [
    {name: "Le S", type: "ski-slope", status: "open", difficulty: "blue"},
    {name: "L'Enversin", type: "ski-slope", status: "closed", difficulty: "red"},
    {name: "Ecole", type: "ski-slope", status: "partial", difficulty: "green"},
    {name: "Ecole", type: "ski-tow", status: "closed", difficulty: null},
  ];
  let available = true;
  let changes = 0;
  const requests = [];
  const context = {
    window: {}, URL, URLSearchParams, console,
    location: {href: "https://example.test/powpow/plan/?qa", search: "?qa"},
    document: {addEventListener() {}},
    setInterval() {}, clearInterval() {},
    fetch: async (url, options) => {
      requests.push({url, options});
      return {ok: available, status: available ? 200 : 503, json: async () => list};
    },
  };
  vm.runInNewContext(readFileSync(resolve(__dirname, "../../plan/js/ouverture.js"), "utf8"), context);
  const geo = {
    runs: [{name: "Le S"}, {name: "L’Enversin"}, {name: "École"}],
    lifts: [{name: "École"}],
  };
  const controller = context.window.Ouverture.start(geo, () => changes++);
  await controller.poll();
  assert.equal(geo.runs[0].difficulty, "blue");
  assert.equal(geo.runs[1].difficulty, "red");
  assert.equal(geo.runs[1].status, "closed");
  assert.equal(geo.runs[2].difficulty, "green");
  assert.equal(geo.lifts[0].status, "closed");
  assert.equal(changes, 1);
  assert(requests.every(r => r.url === "https://example.test/powpow/api/equipments" && r.options.cache === "no-store"));

  list[0].difficulty = "black";
  await controller.poll();
  assert.equal(geo.runs[0].difficulty, "black");
  assert.equal(changes, 2, "a difficulty-only change must refresh the UI");
  await controller.poll();
  assert.equal(changes, 2, "unchanged data must preserve the current UI");

  available = false;
  await controller.poll();
  assert.equal(geo.runs[0].difficulty, "black", "an outage preserves the last known data");
  available = true;
  list = [{name: "Le S", type: "ski-slope", status: "closed", difficulty: "invalid"}];
  await controller.poll();
  assert.equal(geo.runs[0].difficulty, null);
  assert.equal(geo.runs[1].difficulty, null);
  assert.equal(geo.runs[1].status, null);
  assert.equal(geo.lifts[0].status, null);
  controller.stop();
});
