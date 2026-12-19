// Runs the page scripts in a small fake page and checks how the panel fit sizes the panel,
// and how the theme menu works on the ask page.
// Usage: node fit_harness.js <script path>... The scripts run in order in one context.
// Exit code 0 when all cases pass.
"use strict";
const assert = require("node:assert/strict");
const fs = require("node:fs");
const vm = require("node:vm");

const sources = process.argv.slice(2).map((p) => fs.readFileSync(p, "utf8"));
const flush = () => new Promise((resolve) => setImmediate(resolve));

// A small element: attributes, children, listeners, focus and `closest("#id")`.
let focusScrolls = 0;

class Element {
  constructor(tag, doc) {
    Object.assign(this, { tagName: tag.toUpperCase(), doc, attrs: {}, children: [], listeners: {} });
    Object.assign(this, { parentNode: null, hidden: false, id: "" });
  }
  setAttribute(k, v) {
    this.attrs[k] = String(v);
    if (k === "id") { this.id = String(v); }
  }
  getAttribute(k) { return k in this.attrs ? this.attrs[k] : null; }
  removeAttribute(k) { delete this.attrs[k]; }
  appendChild(c) {
    c.parentNode = this;
    this.children.push(c);
    return c;
  }
  addEventListener(type, fn) { (this.listeners[type] = this.listeners[type] || []).push(fn); }
  // A focus without `preventScroll` scrolls the page: the harness counts it.
  focus(o) {
    this.doc.activeElement = this;
    if (!(o && o.preventScroll)) { focusScrolls += 1; }
  }
  closest(sel) {
    for (let n = this; n instanceof Element; n = n.parentNode) {
      if ("#" + n.id === sel) { return n; }
    }
    return null;
  }
}

// Puts a fake localStorage into `ctx`: `storage` is the object behind it, "missing",
// "throws" (each access throws) or "full" (setItem throws).
function fakeStorage(ctx, storage) {
  if (storage === "missing") { return; }
  if (storage === "throws") {
    Object.defineProperty(ctx, "localStorage", { get() { throw new Error("SecurityError"); } });
    return;
  }
  const data = storage === "full" ? {} : storage;
  ctx.localStorage = {
    getItem: (k) => (k in data ? data[k] : null),
    setItem: (k, v) => {
      if (storage === "full") { throw new Error("QuotaExceededError"); }
      data[k] = String(v);
    },
  };
}

// Loads the page script. `title` is the document title, `bodyHeight` the body height in CSS px.
// Each "tree" request is answered by `reply(n)` (n counts from 0) unless `manual` is set:
// then the request waits in `pending` until the test settles it. `storage`: see `fakeStorage`.
function load({ title = "Q", bodyHeight = 100, reply = () => ({}), manual = false, storage = {} }) {
  const resizes = [];
  const pending = [];
  let closes = 0;
  let trees = 0;
  const host = {
    request(cmd, opts) {
      if (cmd === "session.overlay.close") {
        closes += 1;
        return Promise.resolve({});
      }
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
  const capture = {};
  const win = {
    agterm: host,
    addEventListener: (name, fn, useCapture) => {
      if (useCapture === true) { (capture[name] = capture[name] || []).push(fn); } else { listeners[name] = fn; }
    },
  };
  const doc = { title, activeElement: null, listeners: {}, querySelectorAll: () => [] };
  const body = new Element("body", doc);
  body.getBoundingClientRect = () => ({ height: bodyHeight });
  body.parentNode = doc;
  const byId = (id, n = body) => {
    if (n.id === id) { return n; }
    for (const c of n.children) { const f = byId(id, c); if (f) { return f; } }
    return null;
  };
  Object.assign(doc, {
    body,
    documentElement: new Element("html", doc),
    createElement: (tag) => new Element(tag, doc),
    getElementById: (id) => els[id] || byId(id),
    // The page has no `data-timeout` here, so it shows no countdown.
    querySelector: (sel) => (sel === "main" ? new Element("main", doc) : null),
    addEventListener: (type, fn) => { (doc.listeners[type] = doc.listeners[type] || []).push(fn); },
  });
  const ctx = { window: win, document: doc, performance };
  fakeStorage(ctx, storage);
  vm.createContext(ctx);
  for (const source of sources) { vm.runInContext(source, ctx); }
  // The capture listeners of the window run first, then the event bubbles from the target to
  // the document. stopImmediatePropagation stops both.
  const dispatch = (target, type, props = {}) => {
    const ev = {
      type, target, defaultPrevented: false, stopped: false,
      preventDefault() { this.defaultPrevented = true; },
      stopImmediatePropagation() { this.stopped = true; },
      ...props,
    };
    const fns = (capture[type] || []).slice();
    for (let n = target; n; n = n.parentNode) { fns.push(...(n.listeners[type] || [])); }
    for (const fn of fns) {
      if (ev.stopped) { break; }
      fn(ev);
    }
    return ev;
  };
  return {
    resizes,
    pending,
    doc,
    dispatch,
    closes: () => closes,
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

// ---- the theme menu of bridge.js on the ask page ----

const KEY = "nitpickrs.theme";
const MODES = [["System", null], ["Light", "light"], ["Dark", "dark"]];
const theme = (p) => p.doc.documentElement.getAttribute("data-theme");
// The ask page has no slot: the bridge adds the box `#theme` at the end of the body.
function menuOf(p) {
  const slot = p.doc.body.children.find((c) => c.id === "theme");
  assert.ok(slot, "the bridge adds #theme to the body");
  const [gear, list] = slot.children;
  return { gear, list, items: list.children };
}
const click = (p, el) => p.dispatch(el, "click");
const checked = (m) => m.items.map((b) => b.getAttribute("aria-checked"));

for (const [name, value] of MODES) {
  const at = MODES.findIndex(([n]) => n === name);

  test(`ask, theme ${name}: an item click sets data-theme, saves it and checks the item`, async () => {
    const other = value === "dark" ? "light" : "dark";
    const storage = { [KEY]: other };
    const p = load({ storage, reply: () => ({ htmlOverlays: [panel("Q", 1)] }) });
    assert.equal(theme(p), other, "the stored choice applies at start");
    const m = menuOf(p);
    assert.equal(m.list.hidden, true);
    click(p, m.gear);
    assert.equal(m.list.hidden, false);
    assert.equal(m.gear.getAttribute("aria-expanded"), "true");
    assert.deepEqual(checked(m), MODES.map(([, v]) => String(v === other)));
    click(p, m.items[at]);
    assert.equal(theme(p), value);
    assert.equal(storage[KEY], value || "");
    assert.equal(m.list.hidden, true);
    assert.equal(p.doc.activeElement, m.gear);
    click(p, m.gear);
    assert.deepEqual(checked(m), MODES.map(([n]) => String(n === name)));
    assert.equal(p.doc.activeElement, m.items[at], "the open menu focuses the checked item");
    await flush();
    assert.deepEqual(p.resizes, [100], "the page fits as before");
  });

  test(`ask, theme ${name}: Escape closes the menu first, then the page`, () => {
    const p = load({ storage: { [KEY]: value || "" } });
    assert.equal(theme(p), value, "the stored choice applies at start");
    const m = menuOf(p);
    click(p, m.gear);
    const ev = p.dispatch(m.items[at], "keydown", { key: "Escape" });
    assert.ok(ev.defaultPrevented);
    assert.equal(m.list.hidden, true);
    assert.equal(p.closes(), 0, "the menu takes the first Escape");
    p.dispatch(p.doc.body, "keydown", { key: "Escape" });
    assert.equal(p.closes(), 1, "the next Escape closes the page");
  });

  for (const storage of ["missing", "throws", "full"]) {
    test(`ask, theme ${name}: a ${storage} localStorage does not break the page`, async () => {
      const p = load({ storage });
      assert.equal(theme(p), null);
      const m = menuOf(p);
      click(p, m.gear);
      click(p, m.items[at]);
      assert.equal(theme(p), value);
      await flush();
      assert.deepEqual(p.resizes, [100]);
    });
  }
}

test("ask: a click outside closes the menu, a click on the gear toggles it", () => {
  const p = load({});
  const m = menuOf(p);
  click(p, m.gear);
  click(p, m.list);
  assert.equal(m.list.hidden, false);
  click(p, p.doc.body);
  assert.equal(m.list.hidden, true);
  click(p, m.gear);
  click(p, m.gear);
  assert.equal(m.list.hidden, true);
  assert.equal(m.gear.getAttribute("aria-expanded"), "false");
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
