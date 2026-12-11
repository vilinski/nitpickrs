// Runs the page scripts in a small fake page and checks how the panel fit sizes the panel.
// Usage: node fit_harness.js <script path>... The scripts run in order in one context.
// Exit code 0 when all cases pass.
"use strict";
const assert = require("node:assert/strict");
const fs = require("node:fs");
const vm = require("node:vm");

const sources = process.argv.slice(2).map((p) => fs.readFileSync(p, "utf8"));
const flush = () => new Promise((resolve) => setImmediate(resolve));

// Loads the page script. `title` is the document title, `bodyHeight` the body height in CSS px.
// Each "tree" request is answered by `reply(n)` (n counts from 0) unless `manual` is set:
// then the request waits in `pending` until the test settles it.
function load({ title = "Q", bodyHeight = 100, reply, manual = false }) {
  const resizes = [];
  const pending = [];
  let trees = 0;
  const host = {
    request(cmd, opts) {
      if (cmd === "tree") {
        const n = trees++;
        if (manual) {
          return new Promise((resolve, reject) => pending.push({ resolve, reject }));
        }
        return reply(n);
      }
      if (cmd === "session.overlay.resize") {
        resizes.push(opts.args.height);
        return Promise.resolve({});
      }
      throw new Error("unexpected request " + cmd);
    },
  };
  const noop = () => {};
  const els = {
    send: { disabled: false, addEventListener: noop },
    note: { value: "", addEventListener: noop },
    err: {},
  };
  const listeners = {};
  const win = {
    agterm: host,
    addEventListener: (name, fn) => { listeners[name] = fn; },
  };
  const ctx = vm.createContext({
    window: win,
    document: {
      title,
      getElementById: (id) => els[id],
      addEventListener: noop,
      querySelectorAll: () => [],
      body: { getBoundingClientRect: () => ({ height: bodyHeight }) },
    },
  });
  for (const source of sources) { vm.runInContext(source, ctx); }
  return {
    resizes,
    pending,
    trees: () => trees,
    fire: (name) => listeners[name](),
  };
}

const panel = (title, zoom) => ({ title, zoom });
const cases = [];
const test = (name, fn) => cases.push([name, fn]);

test("the first entry decides: height is multiplied by its zoom", async () => {
  const p = load({ reply: () => ({ sessions: [{ htmlOverlays: [panel("Other", 2), panel("Q", 3)] }] }) });
  await flush();
  assert.deepEqual(p.resizes, [200]);
});

test("the height is rounded up after the multiplication", async () => {
  const p = load({ bodyHeight: 100.2, reply: () => ({ htmlOverlays: [panel("Q", 1.5)] }) });
  await flush();
  assert.deepEqual(p.resizes, [151]);
});

test("two panels with the same title: zoom of the first entry", async () => {
  const p = load({ reply: () => ({ htmlOverlays: [panel("Q", 2), panel("Q", 3)] }) });
  await flush();
  assert.deepEqual(p.resizes, [200]);
});

test("no panel with the page title: zoom of the first entry", async () => {
  const p = load({ reply: () => ({ htmlOverlays: [panel("Other", 2)] }) });
  await flush();
  assert.deepEqual(p.resizes, [200]);
});

test("empty titles do not matter: zoom of the first entry", async () => {
  const p = load({ title: " ", reply: () => ({ htmlOverlays: [panel("", 2), panel(" ", 3)] }) });
  await flush();
  assert.deepEqual(p.resizes, [200]);
});

test("an entry without a title still gives its zoom", async () => {
  const p = load({ reply: () => ({ htmlOverlays: [{ zoom: 2 }] }) });
  await flush();
  assert.deepEqual(p.resizes, [200]);
});

test("entries without a valid zoom are skipped: first valid zoom", async () => {
  const bad = [{ title: "Q" }, { title: "Q", zoom: 0 }, { title: "Q", zoom: -1 },
    { title: "Q", zoom: "2" }, { title: "Q", zoom: null }, { title: "Q", zoom: Infinity },
    { title: "Q", zoom: NaN }, null];
  const p = load({ reply: () => ({ htmlOverlays: [...bad, panel("Other", 2), panel("Q", 3)] }) });
  await flush();
  assert.deepEqual(p.resizes, [200]);
});

for (const [name, zoom] of [["missing", undefined], ["zero", 0], ["negative", -2],
  ["string", "2"], ["null", null], ["infinite", Infinity]]) {
  test(`${name} zoom in the only entry: zoom 1`, async () => {
    const p = load({ reply: () => ({ htmlOverlays: [{ title: "Q", zoom }] }) });
    await flush();
    assert.deepEqual(p.resizes, [100]);
  });
}

test("a tree reply without overlays: zoom 1", async () => {
  for (const tree of [null, undefined, "x", 5, {}, { htmlOverlays: "no" }]) {
    const p = load({ reply: () => tree });
    await flush();
    assert.deepEqual(p.resizes, [100], JSON.stringify(tree));
  }
});

test("a rejected tree request: zoom 1", async () => {
  const p = load({ reply: () => Promise.reject(new Error("no")) });
  await flush();
  assert.deepEqual(p.resizes, [100]);
});

test("a tree request that throws: zoom 1", async () => {
  const p = load({ reply: () => { throw new Error("no"); } });
  await flush();
  assert.deepEqual(p.resizes, [100]);
});

test("tree is requested on every run, and the same height is sent once", async () => {
  const p = load({ reply: () => ({ htmlOverlays: [panel("Q", 2)] }) });
  await flush();
  p.fire("resize");
  await flush();
  assert.equal(p.trees(), 2);
  assert.deepEqual(p.resizes, [200]);
});

test("a changed zoom sends a new height on the window resize event", async () => {
  let zoom = 1;
  const p = load({ reply: () => ({ htmlOverlays: [panel("Q", zoom)] }) });
  await flush();
  zoom = 2;
  p.fire("resize");
  await flush();
  assert.deepEqual(p.resizes, [100, 200]);
});

test("an older run does not overwrite a newer one (newer answers first)", async () => {
  const p = load({ manual: true });
  p.fire("resize");
  assert.equal(p.pending.length, 2);
  p.pending[1].resolve({ htmlOverlays: [panel("Q", 2)] });
  await flush();
  p.pending[0].resolve({ htmlOverlays: [panel("Q", 1)] });
  await flush();
  assert.deepEqual(p.resizes, [200]);
});

test("an older run does not overwrite a newer one (older answers first)", async () => {
  const p = load({ manual: true });
  p.fire("resize");
  p.pending[0].resolve({ htmlOverlays: [panel("Q", 1)] });
  await flush();
  assert.deepEqual(p.resizes, []);
  p.pending[1].resolve({ htmlOverlays: [panel("Q", 2)] });
  await flush();
  assert.deepEqual(p.resizes, [200]);
});

(async () => {
  let failed = 0;
  for (const [name, fn] of cases) {
    try {
      await fn();
    } catch (e) {
      failed += 1;
      console.error(`FAIL ${name}: ${e.message}`);
    }
  }
  console.error(`${cases.length - failed}/${cases.length} cases passed`);
  process.exit(failed === 0 ? 0 : 1);
})();
