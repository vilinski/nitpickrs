// Runs bridge.js and review.js in a small fake page and checks how the review page behaves.
// With `ask: true` it runs bridge.js and page.js in a fake ask page.
// Usage: node review_harness.js <bridge.js> <review.js> <page.js>. The bridge runs first.
// The fake has a tree with events that bubble, a host, a clock, timers and a selection.
// Exit code 0 when all cases pass.
"use strict";
const assert = require("node:assert/strict");
const fs = require("node:fs");
const vm = require("node:vm");

const [bridgeJs, reviewJs, askJs] = process.argv.slice(2,5).map((p) => fs.readFileSync(p, "utf8"));
const flush = () => new Promise((resolve) => setImmediate(resolve));

// ---- the fake tree ----

// One simple selector: #id, .class, [attr], tag or tag[attr="value"].
function matches(el, simple) {
  if (el.nodeType !== 1) { return false; }
  if (simple.startsWith("#")) { return el.id === simple.slice(1); }
  if (simple.startsWith(".")) { return el.classList.contains(simple.slice(1)); }
  const a = simple.match(/^(\w*)\[([\w-]+)(?:="([^"]*)")?\]$/);
  if (a) {
    return (!a[1] || el.tagName.toLowerCase() === a[1]) && el.hasAttribute(a[2])
      && (a[3] === undefined || el.getAttribute(a[2]) === a[3]);
  }
  return el.tagName.toLowerCase() === simple;
}
const simples = (sel) => sel.split(",").map((s) => s.trim());

class Text {
  constructor(data) { this.nodeType = 3; this.data = data; this.parentNode = null; }
  get parentElement() { return this.parentNode; }
  get textContent() { return this.data; }
}

let focusScrolls = 0;

class Element {
  constructor(tag, doc) {
    this.nodeType = 1;
    this.tagName = tag.toUpperCase();
    this.doc = doc;
    this.parentNode = null;
    this.childNodes = [];
    this.attrs = {};
    this.cls = new Set();
    this.listeners = {};
    this.scrolls = [];
    this.hidden = false;
    this.value = "";
    this.id = "";
    this.classList = {
      add: (c) => this.cls.add(c),
      remove: (c) => this.cls.delete(c),
      toggle: (c, force) => { if (force) { this.cls.add(c); } else { this.cls.delete(c); } return force; },
      contains: (c) => this.cls.has(c),
    };
  }
  set className(s) { this.cls = new Set(s.split(/\s+/).filter(Boolean)); }
  get className() { return [...this.cls].join(" "); }
  get parentElement() { return this.parentNode; }
  get children() { return this.childNodes.filter((n) => n.nodeType === 1); }
  get nextSibling() {
    const sibs = this.parentNode.childNodes;
    return sibs[sibs.indexOf(this) + 1] || null;
  }
  get textContent() { return this.childNodes.map((n) => n.textContent).join(""); }
  set textContent(s) {
    this.childNodes.forEach((n) => { n.parentNode = null; });
    this.childNodes = [];
    if (s !== "") { this.appendChild(new Text(s)); }
  }
  // As in a browser, the attribute `class` is the class list.
  getAttribute(n) { return n === "class" ? this.className : n in this.attrs ? this.attrs[n] : null; }
  setAttribute(n, v) {
    if (n === "class") { this.className = String(v); return; }
    this.attrs[n] = String(v);
    if (n === "id") { this.id = String(v); }
  }
  hasAttribute(n) { return n in this.attrs; }
  removeAttribute(n) { delete this.attrs[n]; }
  addEventListener(type, fn) { (this.listeners[type] = this.listeners[type] || []).push(fn); }
  // A focus without `preventScroll` scrolls the page: the harness counts it.
  focus(o) {
    this.doc.activeElement = this;
    if (!(o && o.preventScroll)) { focusScrolls += 1; }
  }
  scrollIntoView(opts) { this.scrolls.push(opts); }
  insertBefore(node, ref) {
    // As in a browser: a node inserted before itself stays where it is.
    if (ref === node) { ref = node.nextSibling; }
    if (node.parentNode) {
      const old = node.parentNode.childNodes;
      old.splice(old.indexOf(node), 1);
    }
    const at = ref ? this.childNodes.indexOf(ref) : this.childNodes.length;
    assert.ok(at >= 0, "reference node is not a child");
    this.childNodes.splice(at, 0, node);
    node.parentNode = this;
    return node;
  }
  appendChild(node) { return this.insertBefore(node, null); }
  contains(n) {
    for (; n; n = n.parentNode) { if (n === this) { return true; } }
    return false;
  }
  closest(sel) {
    const list = simples(sel);
    for (let n = this; n && n.nodeType === 1; n = n.parentNode) {
      if (list.some((s) => matches(n, s))) { return n; }
    }
    return null;
  }
  // ":scope > tag, :scope > tag" finds a direct child. A plain selector finds the first
  // descendant in document order.
  querySelector(sel) {
    const list = simples(sel).map((s) => s.replace(/^:scope\s*>\s*/, ""));
    const direct = sel.includes(":scope");
    const find = (n) => {
      for (const c of n.children) {
        if (list.some((s) => matches(c, s))) { return c; }
        const f = direct ? null : find(c);
        if (f) { return f; }
      }
      return null;
    };
    return find(this);
  }
  querySelectorAll(sel) {
    const list = simples(sel);
    const out = [];
    const walk = (n) => n.children.forEach((c) => { if (list.some((s) => matches(c, s))) { out.push(c); } walk(c); });
    walk(this);
    return out;
  }
  remove() {
    if (this.parentNode) { this.parentNode.childNodes.splice(this.parentNode.childNodes.indexOf(this), 1); }
    this.parentNode = null;
  }
  // ---- SVG: the nearest outer svg, and the geometry from the attributes ----
  get ownerSVGElement() { return this.parentNode && this.parentNode.closest ? this.parentNode.closest("svg") : null; }
  get namespaceURI() { return this.ns || "http://www.w3.org/1999/xhtml"; }
  // `x y width height`, or the attribute `bbox` for a shape without them.
  getBBox() {
    const n = (k) => Number(this.attrs[k]);
    if ("bbox" in this.attrs) {
      const [x, y, width, height] = this.attrs.bbox.split(" ").map(Number);
      return { x, y, width, height };
    }
    return { x: n("x"), y: n("y"), width: n("width"), height: n("height") };
  }
  // A path is one straight line `M x1,y1 L x2,y2`.
  line() { return this.attrs.d.match(/-?[\d.]+/g).map(Number); }
  getTotalLength() { const [a, b, c, d] = this.line(); return Math.hypot(c - a, d - b); }
  getPointAtLength(l) {
    const [a, b, c, d] = this.line();
    const t = l / this.getTotalLength();
    return { x: a + (c - a) * t, y: b + (d - b) * t };
  }
}

const SVG = "http://www.w3.org/2000/svg";

// Builds an element: attrs may hold `class`, `hidden`, `value` and any attribute.
function make(doc, tag, attrs = {}, kids = []) {
  const el = new Element(tag, doc);
  for (const [k, v] of Object.entries(attrs)) {
    if (k === "class") { el.className = v; } else if (k === "hidden") { el.hidden = v; } else { el.setAttribute(k, v); }
  }
  for (const kid of kids) { el.appendChild(typeof kid === "string" ? new Text(kid) : kid); }
  return el;
}

// Puts a fake localStorage into the context `ctx`. See `load` for the values of `storage`.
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

// ---- the page ----

// The section "Flow": a flowchart with the nodes A (Plan) and B (Fix) and the edge A->B
// with the label "notes". B has 2 boxes with the same address, as a participant of a sequence
// diagram. A group `g.node` with the address holds the shape and the label of a node, as a
// group `g.edge` holds the path of an edge.
function diagram(e) {
  const D = "h2:Flow/diagram1";
  const edge = { "data-at": D + "/edge:A->B", "data-q": "notes" };
  const node = (id, at, q, y, kids) => e("g", { id, class: "node", bbox: "10 " + y + " 80 30", "data-at": D + "/node:" + at, "data-q": q }, kids);
  const shape = (id, y) => e("rect", { id, x: 10, y, width: 80, height: 30, fill: "var(--dg-bf)", stroke: "var(--dg-bs)" });
  const svg = e("svg", { id: "svg", width: 200, height: 220, viewBox: "0 0 200 220" }, [
    e("rect", { id: "bg", x: 0, y: 0, width: 200, height: 220, fill: "#080809" }),
    e("defs", {}, [e("marker", {}, [e("path", { id: "marker-path", d: "M 0,0 L 10,5" })])]),
    e("g", Object.assign({ id: "edge", class: "edge" }, edge), [
      e("path", { id: "edge-hit", d: "M 50,40 L 50,120", stroke: "transparent" }),
      e("path", { id: "edge-path", class: "edgePath", d: "M 50,40 L 50,120", stroke: "#77777b" }),
    ]),
    e("g", { id: "arrow" }, [e("polygon", { id: "arrowhead", bbox: "46 112 8 8" })]),
    e("rect", Object.assign({ id: "label-bg", x: 40, y: 70, width: 20, height: 10 }, edge)),
    e("g", Object.assign({ id: "label", class: "edgeLabel" }, edge), [e("text", { id: "label-text" }, ["notes"])]),
    node("a", "A", "Plan", 10, [shape("a-shape", 10), e("text", { id: "a-text" }, ["Plan"])]),
    node("b", "B", "Fix", 120, [shape("b-shape", 120), e("path", { id: "b-top", d: "M 10,125 L 90,125", bbox: "10 120 80 10" })]),
    node("b2", "B", "Fix", 180, [shape("b-foot", 180), e("text", { id: "b-text" }, ["Fix"])]),
  ]);
  svg.ns = SVG;
  svg.querySelectorAll("rect").forEach((r) => { r.ns = SVG; });
  assert.equal(svg.querySelectorAll(".node-hit").length, 0, "the page does not need the class node-hit");
  return e("section", { id: "sec4", class: "block", "data-name": "Flow" }, [
    e("button", { id: "mk4", class: "block-marker", type: "button" }),
    e("div", { id: "dg", class: "code-block diagram-block", "data-at": D, "data-q": "flowchart TD A[Plan] -->|notes| B[Fix]", tabindex: "0" },
      [e("span", { id: "lang", class: "diagram-lang" }, ["mermaid"]), svg]),
    e("details", { id: "dg-discussion" }, [e("span", { id: "dg-discussion-q" }, ["Plan"])]),
    e("p", { id: "after", "data-at": "h2:Flow/p1", "data-q": "After.", tabindex: "0" }, ["After."]),
  ]);
}

// Loads the page. Options: `host` (false: no terminal host), `timeout` (data-timeout),
// `idle` (data-idle; null leaves the attribute out), `mode` ("ok" or "reject": the answer of submit requests).
// `diagram` adds the section "Flow" with a flowchart, as `diagram()` builds it.
// `storage` is the object behind localStorage, "missing" (no localStorage), "throws" (each
// access throws) or "full" (setItem throws). `kept` is the text of data-kept.
// `ask` loads the ask page: the options a and b, the note, Send and the time, with page.js.
// `questions` maps the input name of each question of that page to its input type.
function load({ host = true, timeout = 90, idle = 240, mode = "ok", diagram: withDiagram = false, storage = {}, tasks = false, kept = null, ask = false, questions = { q1: "radio" } } = {}) {
  const doc = { activeElement: null, listeners: {}, parentNode: null };
  const e = (tag, attrs, kids) => make(doc, tag, attrs, kids);
  const para = (id, at, q, kids) => e("p", { id, "data-at": at, "data-q": q, tabindex: "0" }, kids);
  const link = e("a", { id: "link", href: "https://example.com" }, ["a link"]);
  const discussion = e("details", { id: "discussion", "data-at": "h2:A/d1", "data-q": "old quote" }, [
    e("span", { id: "discussion-q" }, ["old quote"]), e("button", { id: "reply", class: "reply", type: "button" }, ["Reply"]),
  ]);
  const li2 = e("li", { id: "li2", "data-at": "h2:A/li2", "data-q": "Child item", tabindex: "0" }, ["Child item"]);
  const nested = e("ul", { id: "nested" }, [li2]);
  const li1 = e("li", { id: "li1", "data-at": "h2:A/li1", "data-q": "Parent item", tabindex: "0" },
    [e("span", { id: "li1-text" }, ["Parent item"]), nested]);
  const tr1 = e("tr", { id: "tr1", "data-at": "h2:A/tr1", "data-q": "H", tabindex: "0" }, [e("th", { id: "th" }, ["H"])]);
  const tr2 = e("tr", { id: "tr2", "data-at": "h2:A/tr2", "data-q": "c1", tabindex: "0" }, [e("td", {}, ["c1"])]);
  const table = e("table", { id: "table" }, [e("tbody", {}, [tr1, tr2])]);
  const wrap = e("div", { class: "table-wrap", id: "wrap" }, [table]);
  const empty = e("pre", { id: "empty", "data-at": "h2:A/code1", tabindex: "0" });
  // A task list as the markdown renderer writes it: the box is an empty span, the item keeps
  // the marker text in data-q.
  const task = (n, checked, text) => e("li", { id: `task${n}`, "data-at": `h2:A/li${n}`, "data-q": `[${checked ? "x" : " "}] ${text}`, tabindex: "0" }, [
    e("span", { id: `box${n}`, class: "task", role: "checkbox", "aria-checked": String(checked), "aria-readonly": "true" }), text,
  ]);
  const taskList = tasks ? [e("ul", { id: "tasks" }, [task(3, false, "open task"), task(4, true, "done task")])] : [];
  // Three sections as the markdown renderer writes them: "A" with a heading, one without a name
  // (it starts with a paragraph), and "Empty" that has a button and no block.
  const marker = (id) => e("button", { id, class: "block-marker", type: "button" });
  const heading = e("h2", { id: "head", "data-at": "h2:A", "data-q": "A", tabindex: "0" }, ["A"]);
  const sec1 = e("section", { id: "sec", class: "block", "data-name": "A" }, [
    marker("mk"), heading,
    para("p1", "h2:A/p1", "First paragraph.", ["First ", link, " paragraph."]),
    para("p2", "h2:A/p2", "Second paragraph.", ["Second paragraph."]),
    e("ul", { id: "outer" }, [li1]), ...taskList, wrap, empty, discussion,
  ]);
  const sec2 = e("section", { id: "sec2", class: "block" }, [
    marker("mk2"), para("p3", "p1", "Intro text.", ["Intro text."]),
  ]);
  const sec3 = e("section", { id: "sec3", class: "block", "data-name": "Empty" }, [marker("mk3")]);
  const docEl = e("div", { id: "doc" }, [sec1, sec2, sec3].concat(withDiagram ? [diagram(e)] : []));
  const cardEl = e("div", { id: "card", hidden: true }, [
    e("div", {}, [e("span", { id: "card-at" }), e("span", { id: "card-quote" })]),
    e("textarea", { id: "card-note" }),
    e("button", { id: "card-add" }), e("button", { id: "card-cancel" }),
  ]);
  const bar = e("div", { id: "bar" }, [
    e("ul", { id: "queue" }), e("div", { id: "confirm", hidden: true }),
    e("button", { id: "send" }, ["Send without notes"]), e("div", { id: "err" }),
  ]);
  const chip = e("button", { id: "countdown", hidden: true }, [
    e("svg", {}, [e("use", { id: "chip-icon", href: "#i-clock" })]), e("span", { id: "countdown-text" }),
  ]);
  const paused = e("div", { id: "paused", hidden: true });
  const top = e("header", { class: "top-bar" }, [
    e("span", { id: "note-count" }, ["0 notes"]), chip, e("span", { id: "theme" }),
  ]);
  const mainAttrs = { id: "review", "data-timeout": String(timeout) };
  if (idle !== null) { mainAttrs["data-idle"] = String(idle); }
  if (kept !== null) { mainAttrs["data-kept"] = kept; }
  // An input of a browser has the properties `name`, `type`, `value` and `checked`.
  const option = (name, type, v) => {
    const i = Object.assign(e("input", { id: `${name}-${v}`, name }), { name, type, value: v, checked: false });
    return e("label", { id: `card-${name}-${v}`, class: "card" }, [i]);
  };
  const cards = Object.entries(questions)
    .flatMap(([name, type]) => ["a", "b"].map((v) => option(name, type, v)));
  const askMain = () => {
    const attrs = { "data-timeout": String(timeout) };
    if (kept !== null) { attrs["data-kept"] = kept; }
    return e("main", attrs, [
      e("header", { class: "hl" }, [chip]), paused, ...cards,
      e("textarea", { id: "note" }), e("button", { id: "send" }), e("div", { id: "err" }),
    ]);
  };
  const main = ask ? askMain() : e("main", mainAttrs, [top, paused, docEl, cardEl, bar]);
  const body = e("body", {}, [main]);
  body.getBoundingClientRect = () => ({ height: 100 });
  body.parentNode = doc;
  doc.body = body;
  const byId = (id) => {
    const find = (n) => {
      if (n.id === id) { return n; }
      for (const c of n.children) { const f = find(c); if (f) { return f; } }
      return null;
    };
    return find(body);
  };

  const calls = [];
  const hostObj = {
    request(cmd, opts) {
      calls.push({ cmd, args: opts && opts.args });
      if (cmd === "session.overlay.submit" && mode === "reject") { return Promise.reject(new Error("refused")); }
      return Promise.resolve({});
    },
  };

  // Clock, timers and selection.
  const clock = { t: 0 };
  const timeouts = [];
  const intervals = [];
  const selection = { text: "", start: null };
  const windowListeners = {};
  const windowCapture = {};
  const win = {
    addEventListener: (n, fn, capture) => {
      if (capture === true) { (windowCapture[n] = windowCapture[n] || []).push(fn); } else { windowListeners[n] = fn; }
    },
    getSelection: () => ({
      isCollapsed: selection.text === "",
      rangeCount: selection.text === "" ? 0 : 1,
      toString: () => selection.text,
      getRangeAt: () => ({ startContainer: selection.start }),
    }),
  };
  if (host) { win.agterm = hostObj; }

  Object.assign(doc, {
    body,
    documentElement: new Element("html", doc),
    getElementById: byId,
    querySelector: (s) => body.querySelector(s),
    querySelectorAll: (s) => body.querySelectorAll(s),
    createElement: (tag) => new Element(tag, doc),
    createElementNS: (ns, tag) => Object.assign(new Element(tag, doc), { ns }),
    listenerOptions: [],
    addEventListener: (type, fn, options) => {
      (doc.listeners[type] = doc.listeners[type] || []).push(fn);
      doc.listenerOptions.push({ type, options });
    },
  });
  const ctx = {
    window: win,
    document: doc,
    performance: { now: () => clock.t },
    setTimeout: (fn) => { timeouts.push(fn); return timeouts.length; },
    setInterval: (fn, ms) => { intervals.push({ fn, ms }); return intervals.length; },
  };
  fakeStorage(ctx, storage);
  vm.createContext(ctx);
  for (const source of [bridgeJs, ask ? askJs : reviewJs]) { vm.runInContext(source, ctx); }

  // The capture listeners of the window run first, then the event bubbles from the target to
  // the document. stopImmediatePropagation stops both.
  function dispatch(target, type, props = {}) {
    const ev = {
      type, target, defaultPrevented: false, stopped: false,
      preventDefault() { this.defaultPrevented = true; },
      stopImmediatePropagation() { this.stopped = true; },
      ...props,
    };
    const fns = (windowCapture[type] || []).slice();
    for (let n = target; n; n = n.parentNode) { fns.push(...((n.listeners || {})[type] || [])); }
    for (const fn of fns) {
      if (ev.stopped) { break; }
      fn(ev);
    }
    return ev;
  }
  const submits = () => calls
    .filter((c) => c.cmd === "session.overlay.submit")
    .map((c) => JSON.parse(c.args.value));
  const p = {
    $: byId, doc, calls, submits, dispatch, intervals,
    closes: () => calls.filter((c) => c.cmd === "session.overlay.close").length,
    run0: () => { timeouts.splice(0).forEach((fn) => fn()); },
    mouseup(el) { return dispatch(el, "mouseup"); },
    click(el) { dispatch(el, "mouseup"); p.run0(); },
    clickButton(id) { dispatch(byId(id), "click"); },
    select(text, start) { selection.text = text; selection.start = start; },
    clearSelection() { selection.text = ""; selection.start = null; },
    key(key, props = {}) { return dispatch(props.target || body, "keydown", { key, ...props }); },
    type(text, id = "card-note") { byId(id).value = text; dispatch(byId(id), "input"); },
    // A press of the mouse on the time and its click: a pause or a resume.
    chip(target = byId("countdown")) { dispatch(target, "mousedown"); dispatch(target, "click"); },
    add(el, text) { p.click(el); p.type(text); p.clickButton("card-add"); },
    delay(ms) { clock.t += ms; },
    advance(ms) {
      for (let left = ms; left > 0; left -= 500) {
        clock.t += 500;
        intervals.forEach((i) => i.fn());
      }
    },
    queue() {
      const has = (el, name) => el.children.find((c) => c.classList.contains(name));
      return byId("queue").children.map((li) => {
        const text = has(li, "text");
        const label = has(li, "label");
        return {
          icon: li.innerHTML,
          label: label ? label.textContent : null,
          q: (has(text, "q") || { textContent: null }).textContent,
          n: has(text, "n").textContent,
          ed: has(li, "ed"),
          rm: has(li, "rm"),
        };
      });
    },
    text: (id) => byId(id).textContent,
    focused: () => doc.activeElement,
    fireWindow: (n) => windowListeners[n](),
  };
  return p;
}

// ---- the cases ----

const cases = [];
const test = (name, fn) => cases.push([name, fn]);
const SUBMIT = "session.overlay.submit";

test("a click on a block opens the card after it, with the data-q quote", () => {
  const p = load();
  p.mouseup(p.$("p1"));
  assert.equal(p.$("card").hidden, true, "the card waits for the timer");
  p.run0();
  assert.equal(p.$("card").hidden, false);
  assert.equal(p.$("p1").nextSibling, p.$("card"));
  assert.equal(p.text("card-quote"), "First paragraph.");
  assert.equal(p.focused(), p.$("card-note"));
  assert.ok(p.$("p1").classList.contains("card-here"));
});

test("a click on an element inside a block finds the block", () => {
  const p = load();
  p.click(p.$("li1-text"));
  assert.equal(p.text("card-quote"), "Parent item");
});

test("a list item: the card goes before its nested list, or at its end", () => {
  const p = load();
  p.click(p.$("li1"));
  assert.equal(p.$("card").parentNode, p.$("li1"));
  assert.equal(p.$("card").nextSibling, p.$("nested"));
  p.click(p.$("li2"));
  assert.equal(p.$("card").parentNode, p.$("li2"));
  assert.equal(p.$("card").nextSibling, null);
  assert.ok(!p.$("li1").classList.contains("card-here"), "the old block loses the class");
  assert.ok(p.$("li2").classList.contains("card-here"));
});

const boxes = (p) => [p.$("box3"), p.$("box4")].map((b) => b.getAttribute("aria-checked"));

test("a task item: a click on the item or on its box opens the card, the box stays", () => {
  for (const id of ["task4", "box4"]) {
    const p = load({ tasks: true });
    p.click(p.$(id));
    assert.equal(p.$("card").hidden, false, id);
    assert.equal(p.$("card").parentNode, p.$("task4"), id);
    assert.equal(p.text("card-quote"), "[x] done task", id);
    p.dispatch(p.$(id), "click");
    p.key(" ", { target: p.$("task4") });
    p.key("Enter", { target: p.$("task3") });
    p.click(p.$("box3"));
    assert.deepEqual(boxes(p), ["false", "true"], id);
  }
});

test("a note on a task item keeps the address and the quote with the marker", () => {
  const p = load({ tasks: true });
  p.add(p.$("box4"), "who checked it?");
  p.add(p.$("task3"), "when?");
  p.clickButton("send");
  assert.deepEqual(p.submits(), [{
    done: true,
    notes: [
      { at: "h2:A/li4", quote: "[x] done task", note: "who checked it?" },
      { at: "h2:A/li3", quote: "[ ] open task", note: "when?" },
    ],
  }]);
  assert.deepEqual(boxes(p), ["false", "true"]);
});

test("a table row: the card goes after the table wrapper, not into it", () => {
  const p = load();
  p.click(p.$("tr2"));
  assert.equal(p.$("wrap").nextSibling, p.$("card"));
  assert.equal(p.$("table").nextSibling, null);
  assert.equal(p.text("card-quote"), "c1");
  p.click(p.$("th"));
  assert.equal(p.$("wrap").nextSibling, p.$("card"));
  assert.equal(p.text("card-quote"), "H");
});

test("a selection: whitespace runs are one space, the start block counts", () => {
  const p = load();
  const start = p.$("p1").childNodes[0];
  p.select("  switch \n\t DNS  and more  ", start);
  p.click(p.$("p2"));
  assert.equal(p.text("card-quote"), "switch DNS and more");
  assert.equal(p.$("p1").nextSibling, p.$("card"));
  p.type("who?");
  p.clickButton("card-add");
  assert.deepEqual(p.queue().map((i) => [i.q, i.n]), [["switch DNS and more", "who?"]]);
});

test("a selection that starts in an element node finds its block", () => {
  const p = load();
  p.select("Second", p.$("p2"));
  p.click(p.$("p1"));
  assert.equal(p.$("p2").nextSibling, p.$("card"));
});

test("a click clears an old selection before the timer runs", () => {
  const p = load();
  p.select("old selection", p.$("p1").childNodes[0]);
  p.mouseup(p.$("p2"));
  p.clearSelection();
  p.run0();
  assert.equal(p.text("card-quote"), "Second paragraph.");
  assert.equal(p.$("p2").nextSibling, p.$("card"));
});

test("a click on a link, in the card or in a discussion opens nothing", () => {
  const p = load();
  for (const el of [p.$("link"), p.$("discussion"), p.$("discussion-q"), p.$("doc")]) { p.click(el); }
  assert.equal(p.$("card").hidden, true);
  p.click(p.$("p1"));
  p.type("keep");
  p.click(p.$("card-note"));
  p.click(p.$("card-quote"));
  assert.equal(p.$("card").parentNode.id, "sec");
  assert.equal(p.$("card-note").value, "keep");
  assert.equal(p.queue().length, 0);
});

test("a selection that starts in a discussion opens nothing", () => {
  const p = load();
  p.select("old", p.$("discussion-q").childNodes[0]);
  p.click(p.$("p1"));
  assert.equal(p.$("card").hidden, true);
});

test("Reply opens the card after the discussion and sends its address", () => {
  const p = load();
  p.click(p.$("reply"));
  assert.equal(p.$("card").hidden, true, "the end of a press alone opens nothing");
  p.dispatch(p.$("reply"), "click");
  assert.equal(p.$("discussion").nextSibling, p.$("card"));
  assert.equal(p.$("card-note").placeholder, "Write a reply…");
  assert.equal(p.focused(), p.$("card-note"));
  p.type("and then?");
  p.clickButton("card-add");
  assert.ok(noted(p, "discussion"));
  p.dispatch(p.$("reply"), "click");
  assert.equal(p.$("card-note").value, "and then?", "a second press edits the reply");
  p.clickButton("send");
  assert.deepEqual(p.submits(), [{ done: true, notes: [{ at: "h2:A/d1", quote: "old quote", note: "and then?" }] }]);
});

test("the button of a section that starts with a discussion opens its first block", () => {
  const p = load();
  p.$("sec2").insertBefore(p.$("discussion"), p.$("p3"));
  p.dispatch(p.$("mk2"), "click");
  assert.equal(p.$("p3").nextSibling, p.$("card"));
});

test("Enter on a focused block opens the card, Enter elsewhere does not", () => {
  const p = load();
  const ev = p.key("Enter", { target: p.$("p2") });
  assert.equal(ev.defaultPrevented, true);
  assert.equal(p.$("p2").nextSibling, p.$("card"));
  assert.equal(p.text("card-quote"), "Second paragraph.");
  p.key("Enter", { target: p.$("link") });
  p.key("Enter", { target: p.$("card-note") });
  assert.equal(p.$("p2").nextSibling, p.$("card"));
  assert.equal(p.queue().length, 0);
});

test("Add note queues the trimmed text, closes the card and shows quote and note", () => {
  const p = load();
  p.click(p.$("p1"));
  p.type("  who owns this?  ");
  p.clickButton("card-add");
  assert.equal(p.$("card").hidden, true);
  assert.ok(!p.$("p1").classList.contains("card-here"));
  assert.deepEqual(p.queue().map((i) => [i.q, i.n]), [["First paragraph.", "who owns this?"]]);
  assert.match(p.queue()[0].rm.getAttribute("aria-label"), /^Remove note 1$/);
});

test("a blank text adds nothing", () => {
  const p = load();
  p.click(p.$("p1"));
  p.type("   \n ");
  p.clickButton("card-add");
  assert.equal(p.queue().length, 0);
  assert.equal(p.$("card").hidden, false, "the card stays open");
  assert.equal(p.text("send"), "Send without notes");
});

test("the queue text is set with textContent: markup stays text", () => {
  const p = load();
  p.add(p.$("p1"), "<img src=x onerror=alert(1)>");
  const li = p.$("queue").children[0];
  // Name of the section, text (quote and note), Edit and Delete; the icon is markup of the page.
  assert.deepEqual(li.children.map((c) => c.className), ["label", "text", "ed", "rm"]);
  assert.equal(p.queue()[0].n, "<img src=x onerror=alert(1)>");
  assert.equal(li.children.filter((c) => c.tagName === "IMG").length, 0);
  // A quote from a text selection and a name of a section are text too.
  p.select("<b>x</b>", p.$("p2").childNodes[0]);
  p.click(p.$("p2"));
  p.type("n");
  p.clickButton("card-add");
  assert.equal(p.queue()[1].q, "<b>x</b>");
  p.$("queue").children.forEach((row) => {
    assert.equal(row.children.filter((c) => c.tagName === "B").length, 0);
  });
});

test("a block without text gives a note without a quote", () => {
  const p = load();
  p.add(p.$("empty"), "what is here?");
  assert.equal(p.queue()[0].q, null);
  p.clickButton("send");
  assert.deepEqual(p.submits()[0].notes, [{ at: "h2:A/code1", note: "what is here?" }]);
  assert.deepEqual(Object.keys(p.submits()[0].notes[0]), ["at", "note"]);
});

test("a queued note can be removed, the others stay", () => {
  const p = load();
  p.add(p.$("p1"), "one");
  p.add(p.$("p2"), "two");
  p.add(p.$("li2"), "three");
  assert.equal(p.text("send"), "Send 3 notes");
  p.queue()[1].rm.listeners.click[0]();
  assert.deepEqual(p.queue().map((i) => i.n), ["one", "three"]);
  assert.equal(p.text("send"), "Send 2 notes");
  p.clickButton("send");
  assert.deepEqual(p.submits()[0].notes.map((n) => n.note), ["one", "three"]);
});

test("another block with a started text queues that text first", () => {
  const p = load();
  p.click(p.$("p1"));
  p.type("first");
  p.click(p.$("p2"));
  assert.deepEqual(p.queue().map((i) => [i.q, i.n]), [["First paragraph.", "first"]]);
  assert.equal(p.$("card-note").value, "");
  assert.equal(p.$("p2").nextSibling, p.$("card"));
  p.click(p.$("li2"));
  assert.equal(p.queue().length, 1, "a card without text queues nothing");
});

test("Cancel drops the started text", () => {
  const p = load();
  p.click(p.$("p1"));
  p.type("dropped");
  p.clickButton("card-cancel");
  assert.equal(p.$("card").hidden, true);
  assert.equal(p.queue().length, 0);
  p.click(p.$("p2"));
  assert.equal(p.$("card-note").value, "");
  assert.equal(p.text("send"), "Send without notes");
  p.clickButton("send");
  assert.deepEqual(p.submits(), [{ done: true, notes: [] }]);
});

test("Send without notes submits an empty list, with the fixed argument shape", () => {
  const p = load();
  assert.equal(p.text("send"), "Send without notes");
  p.clickButton("send");
  const call = p.calls.find((c) => c.cmd === SUBMIT);
  assert.deepEqual(Object.keys(call.args), ["value"]);
  assert.equal(typeof call.args.value, "string");
  assert.equal(call.args.value, '{"done":true,"notes":[]}');
});

test("Send submits the queue, and a started text goes with it", () => {
  const p = load();
  p.add(p.$("p1"), "one");
  p.click(p.$("li1"));
  p.type("started");
  assert.equal(p.text("send"), "Send 2 notes");
  p.clickButton("send");
  assert.deepEqual(p.submits(), [{
    done: true,
    notes: [
      { at: "h2:A/p1", quote: "First paragraph.", note: "one" },
      { at: "h2:A/li1", quote: "Parent item", note: "started" },
    ],
  }]);
});

test("a started text with only blanks does not count", () => {
  const p = load();
  p.click(p.$("p1"));
  p.type("   ");
  assert.equal(p.text("send"), "Send without notes");
  p.clickButton("send");
  assert.deepEqual(p.submits(), [{ done: true, notes: [] }]);
});

test("a second Send does not submit again", () => {
  const p = load();
  p.clickButton("send");
  p.clickButton("send");
  p.key("Enter", { ctrlKey: true });
  assert.equal(p.submits().length, 1);
});

test("a failed Send shows the error and can be repeated", async () => {
  const p = load({ mode: "reject" });
  p.add(p.$("p1"), "one");
  p.clickButton("send");
  p.clickButton("send");
  assert.equal(p.submits().length, 1, "no second submit while the first runs");
  await flush();
  assert.match(p.text("err"), /^Send failed: Error: refused/);
  p.clickButton("send");
  assert.equal(p.submits().length, 2);
  assert.deepEqual(p.submits()[1], p.submits()[0]);
});

test("Send without a terminal host shows the error and can be repeated", () => {
  const p = load({ host: false });
  assert.match(p.text("err"), /No terminal host found/);
  p.clickButton("send");
  assert.match(p.text("err"), /^No terminal host found .* Cannot send the notes\.$/);
  p.clickButton("send");
  assert.equal(p.calls.length, 0);
});

test("Ctrl+Enter and Cmd+Enter: add the note when the card is open, otherwise send", () => {
  for (const mod of ["ctrlKey", "metaKey"]) {
    const p = load();
    p.click(p.$("p1"));
    p.type("one");
    const ev = p.key("Enter", { [mod]: true, target: p.$("card-note") });
    assert.equal(ev.defaultPrevented, true);
    assert.equal(p.$("card").hidden, true);
    assert.deepEqual(p.queue().map((i) => i.n), ["one"]);
    assert.equal(p.submits().length, 0);
    p.key("Enter", { [mod]: true });
    assert.deepEqual(p.submits(), [{ done: true, notes: [{ at: "h2:A/p1", quote: "First paragraph.", note: "one" }] }]);
  }
});

test("the deadline with a queue: done is false, once", () => {
  const p = load({ timeout: 90 });
  p.add(p.$("p1"), "one");
  p.advance(79500);
  assert.equal(p.submits().length, 0, "not due at 79.5 s");
  p.advance(500);
  assert.deepEqual(p.submits(), [{ done: false, notes: [{ at: "h2:A/p1", quote: "First paragraph.", note: "one" }] }]);
  p.advance(10000);
  assert.equal(p.submits().length, 1);
});

test("the deadline with only a started text sends it", () => {
  const p = load({ timeout: 30 });
  p.click(p.$("p2"));
  p.type("typing");
  p.advance(20000);
  assert.deepEqual(p.submits(), [{ done: false, notes: [{ at: "h2:A/p2", quote: "Second paragraph.", note: "typing" }], draft: 0 }]);
});

test("the deadline without notes sends an empty list, without a draft, once", () => {
  const p = load({ timeout: 30 });
  p.click(p.$("p2"));
  p.type("  ");
  p.advance(19500);
  assert.equal(p.submits().length, 0);
  p.advance(500);
  assert.deepEqual(p.submits(), [{ done: false, notes: [] }]);
  p.advance(20000);
  assert.equal(p.submits().length, 1);
});

test("the deadline after Send sends nothing more", () => {
  const p = load({ timeout: 30 });
  p.add(p.$("p1"), "one");
  p.clickButton("send");
  p.advance(40000);
  assert.deepEqual(p.submits().map((s) => s.done), [true]);
});

test("the deadline after a failed Send tries again", async () => {
  const p = load({ timeout: 30, mode: "reject" });
  p.add(p.$("p1"), "one");
  p.clickButton("send");
  await flush();
  p.advance(20000);
  assert.deepEqual(p.submits().map((s) => s.done), [true, false]);
});

test("the deadline for a short timeout is at half of the time, or 10 s before", () => {
  for (const [timeout, due] of [[2, 1000], [3, 1500], [4, 2000], [10, 5000], [20, 10000], [30, 20000]]) {
    const p = load({ timeout });
    p.add(p.$("p1"), "one");
    p.advance(due - 500);
    assert.equal(p.submits().length, 0, `timeout ${timeout}: not due at ${due - 500} ms`);
    p.advance(500);
    assert.equal(p.submits().length, 1, `timeout ${timeout}: due at ${due} ms`);
  }
});

test("without a host there is no deadline", () => {
  const p = load({ host: false, timeout: 3 });
  assert.equal(p.intervals.length, 0);
  p.add(p.$("p1"), "one");
  p.advance(10000);
  assert.equal(p.calls.length, 0);
});

test("the page checks the deadline every 500 ms", () => {
  const p = load();
  assert.deepEqual(p.intervals.map((i) => i.ms), [500]);
});

// ---- idle ----

const ACTIVITY = ["keydown", "input", "mousedown", "selectionchange", "scroll", "wheel"];

test("idle without notes sends an empty list with done false, once", () => {
  const p = load({ timeout: 600, idle: 240 });
  p.advance(239500);
  assert.equal(p.submits().length, 0, "not idle at 239.5 s");
  p.advance(500);
  assert.deepEqual(p.submits(), [{ done: false, notes: [] }]);
  p.advance(20000);
  assert.equal(p.submits().length, 1);
});

test("idle with a queue and a started text sends them", () => {
  const p = load({ timeout: 600, idle: 10 });
  p.add(p.$("p1"), "one");
  p.click(p.$("p2"));
  p.type("typing");
  p.advance(10000);
  assert.deepEqual(p.submits(), [{
    done: false,
    notes: [
      { at: "h2:A/p1", quote: "First paragraph.", note: "one" },
      { at: "h2:A/p2", quote: "Second paragraph.", note: "typing" },
    ],
    draft: 1,
  }]);
});

test("each kind of activity starts the idle time again, on an element or on the document", () => {
  for (const type of ACTIVITY) {
    for (const onDoc of [false, true]) {
      const p = load({ timeout: 600, idle: 10 });
      p.advance(9500);
      p.dispatch(onDoc ? p.doc : p.$("p1"), type);
      p.advance(9500);
      assert.equal(p.submits().length, 0, `${type} (${onDoc ? "document" : "element"}): restarted`);
      p.advance(500);
      assert.equal(p.submits().length, 1, `${type} (${onDoc ? "document" : "element"}): idle again`);
    }
  }
});

test("a mouse move is no activity", () => {
  const p = load({ timeout: 600, idle: 10 });
  p.advance(9500);
  p.dispatch(p.$("p1"), "mousemove");
  p.dispatch(p.doc, "mousemove");
  p.advance(500);
  assert.equal(p.submits().length, 1);
});

test("the activity listeners capture and are passive, and there is no mousemove listener", () => {
  const p = load();
  assert.equal(p.doc.listeners.mousemove, undefined);
  for (const type of ACTIVITY) {
    // The keydown handler of the keys has no options and is not an activity listener.
    const opts = p.doc.listenerOptions.filter((o) => o.type === type && o.options).map((o) => o.options);
    // JSON, because the options object comes from the realm of the page.
    assert.equal(JSON.stringify(opts), '[{"capture":true,"passive":true}]', type);
  }
});

test("with constant activity the total deadline still sends the notes", () => {
  const p = load({ timeout: 30, idle: 10 });
  p.add(p.$("p1"), "one");
  for (let t = 0; t < 19500; t += 500) {
    p.dispatch(p.$("p1"), "keydown", { key: "a" });
    p.advance(500);
  }
  assert.equal(p.submits().length, 0, "active and not due");
  p.dispatch(p.$("p1"), "keydown", { key: "a" });
  p.advance(500);
  assert.deepEqual(p.submits().map((s) => s.done), [false]);
  assert.equal(p.submits()[0].notes.length, 1);
});

test("a timeout shorter than the idle time sends at the deadline, not by idleness", () => {
  const p = load({ timeout: 30, idle: 25 });
  p.advance(19500);
  assert.equal(p.submits().length, 0, "no send before the deadline");
  p.advance(500);
  assert.deepEqual(p.submits(), [{ done: false, notes: [] }]);
  p.advance(40000);
  assert.equal(p.submits().length, 1);
});

test("after Send nothing more is sent by idleness", () => {
  const p = load({ timeout: 600, idle: 10 });
  p.clickButton("send");
  p.advance(60000);
  assert.deepEqual(p.submits().map((s) => s.done), [true]);
});

test("after a rejected idle send the next tick tries again", async () => {
  const p = load({ timeout: 600, idle: 10, mode: "reject" });
  p.advance(10000);
  await flush();
  p.advance(500);
  assert.deepEqual(p.submits().map((s) => s.done), [false, false]);
});

test("three rejected timeout submissions try a short error and then close", async () => {
  for (const ask of [true,false]) {
    const p = load({ask, timeout:2, mode:"reject"});
    for (let i=0; i<10; i++) {
      p.advance(500);
      await flush();
    }
    assert.equal(p.submits().length, 4);
    assert.deepEqual(p.submits()[3], {failed:true});
    assert.equal(p.closes(), 1);
  }
});

test("a missing or invalid data-idle turns only the idle rule off", () => {
  for (const idle of [null, "abc", "0"]) {
    const p = load({ timeout: 30, idle });
    p.advance(19500);
    assert.equal(p.submits().length, 0, `idle ${idle}: no idle send`);
    p.advance(500);
    assert.equal(p.submits().length, 1, `idle ${idle}: the deadline still works`);
  }
});

test("without a host there is no timer for idleness", () => {
  const p = load({ host: false, timeout: 600, idle: 1 });
  assert.equal(p.intervals.length, 0);
  p.advance(10000);
  assert.equal(p.calls.length, 0);
});

test("Escape closes an open card and drops its text, without closing the page", () => {
  const p = load();
  p.add(p.$("p1"), "queued");
  p.click(p.$("p2"));
  p.type("dropped");
  const ev = p.key("Escape", { target: p.$("card-note") });
  assert.equal(ev.defaultPrevented, true);
  assert.equal(p.$("card").hidden, true);
  assert.equal(p.closes(), 0);
  assert.equal(p.$("confirm").hidden, true);
  assert.deepEqual(p.queue().map((i) => i.n), ["queued"]);
  assert.equal(p.text("send"), "Send 1 note");
});

test("Escape with an empty queue closes the page", () => {
  const p = load();
  p.key("Escape");
  assert.equal(p.closes(), 1);
  assert.equal(p.$("confirm").hidden, true);
  const close = p.calls.find((c) => c.cmd === "session.overlay.close");
  assert.equal(JSON.stringify(close.args), "{}");
});

test("Escape with notes asks first, the second Escape closes", () => {
  const p = load();
  p.add(p.$("p1"), "one");
  p.add(p.$("p2"), "two");
  p.key("Escape");
  assert.equal(p.closes(), 0);
  assert.equal(p.$("confirm").hidden, false);
  assert.equal(p.text("confirm"), "2 notes not sent. Press Escape again to close without sending");
  p.key("Escape");
  assert.equal(p.closes(), 1);
});

test("another action hides the question again", () => {
  const actions = [
    (p) => p.add(p.$("p2"), "two"),
    (p) => p.click(p.$("p2")),
    (p) => p.queue()[0].rm.listeners.click[0](),
    (p) => p.key("Enter", { target: p.$("p2") }),
    (p) => p.queue()[0].ed.listeners.click[0](),
  ];
  for (const [i, act] of actions.entries()) {
    const p = load();
    p.add(p.$("p1"), "one");
    p.key("Escape");
    assert.equal(p.$("confirm").hidden, false);
    act(p);
    assert.equal(p.$("confirm").hidden, true, `action ${i}`);
    assert.equal(p.closes(), 0, `action ${i}`);
  }
});

test("after another action the first Escape asks again", () => {
  const p = load();
  p.add(p.$("p1"), "one");
  p.key("Escape");
  p.click(p.$("p2"));
  p.key("Escape");
  p.key("Escape");
  assert.equal(p.closes(), 0);
  assert.equal(p.$("confirm").hidden, false);
  assert.match(p.text("confirm"), /^1 note not sent\./);
  p.key("Escape");
  assert.equal(p.closes(), 1);
});

test("Escape while an input method composes text does nothing", () => {
  const p = load();
  p.add(p.$("p1"), "one");
  const ev = p.key("Escape", { isComposing: true });
  assert.equal(ev.defaultPrevented, false);
  assert.equal(p.$("confirm").hidden, true);
  p.click(p.$("p2"));
  p.key("Escape", { isComposing: true });
  assert.equal(p.$("card").hidden, false);
  assert.equal(p.closes(), 0);
});

test("Escape after Send closes at once", () => {
  const p = load();
  p.add(p.$("p1"), "one");
  p.clickButton("send");
  p.key("Escape");
  assert.equal(p.closes(), 1);
});

// ---- marker and editing of queued notes (R-14) ----

const noted = (p, id) => p.$(id).classList.contains("noted");
const edit = (p, i) => p.queue()[i].ed.listeners.click[0]();
const remove = (p, i) => p.queue()[i].rm.listeners.click[0]();
const FIRST = { at: "h2:A/p1", quote: "First paragraph.", note: "one" };
const SECOND = { at: "h2:A/p2", quote: "Second paragraph.", note: "two" };
const THIRD = { at: "h2:A/li2", quote: "Child item", note: "three" };

// Three notes in the queue, the card closed.
function three() {
  const p = load();
  p.add(p.$("p1"), "one");
  p.add(p.$("p2"), "two");
  p.add(p.$("li2"), "three");
  return p;
}

test("the marker appears after Add and stays after the card closes", () => {
  const p = load();
  p.click(p.$("p1"));
  p.type("started");
  assert.ok(!noted(p, "p1"), "a started note alone does not set it");
  p.clickButton("card-add");
  assert.ok(noted(p, "p1"));
  assert.ok(!noted(p, "p2"));
  p.click(p.$("p2"));
  p.key("Escape");
  assert.ok(noted(p, "p1"), "stays while other cards open and close");
  assert.ok(!noted(p, "p2"));
});

test("a started note that goes into the queue by opening another card sets the marker", () => {
  const p = load();
  p.click(p.$("tr2"));
  p.type("row");
  assert.ok(!noted(p, "tr2"));
  p.click(p.$("p1"));
  assert.ok(noted(p, "tr2"), "the table row too");
});

test("a discussion without a queued reply does not set the marker", () => {
  const p = load();
  assert.ok(!noted(p, "discussion"));
  assert.ok(!noted(p, "p1"));
});

test("a block with 2 notes keeps the marker until the last one is removed", () => {
  const p = load();
  p.add(p.$("p1"), "whole");
  p.select("First", p.$("p1").childNodes[0]);
  p.click(p.$("p1"));
  p.type("part");
  p.clickButton("card-add");
  p.clearSelection();
  assert.equal(p.queue().length, 2);
  remove(p, 0);
  assert.ok(noted(p, "p1"));
  remove(p, 0);
  assert.ok(!noted(p, "p1"));
  assert.equal(p.queue().length, 0);
});

test("a removal of a note in another block keeps the marker of this one", () => {
  const p = three();
  remove(p, 1);
  assert.ok(noted(p, "p1"));
  assert.ok(!noted(p, "p2"));
  assert.ok(noted(p, "li2"));
});

test("Edit in the queue row opens the card at the block with the old quote and text", () => {
  const p = three();
  edit(p, 1);
  assert.equal(p.$("card").hidden, false);
  assert.equal(p.$("p2").nextSibling, p.$("card"));
  assert.equal(p.text("card-quote"), "Second paragraph.");
  assert.equal(p.$("card-note").value, "two");
  assert.equal(p.text("card-add"), "Save note");
  assert.equal(p.focused(), p.$("card-note"));
  assert.equal(JSON.stringify(p.$("card").scrolls), '[{"block":"center"}]');
  assert.ok(p.$("p2").classList.contains("card-here"));
  assert.ok(noted(p, "p2"), "the marker stays");
});

test("the Edit button is before the remove button, with a label that counts from 1", () => {
  const p = three();
  const li = p.$("queue").children[2];
  const kinds = li.children.filter((c) => c.tagName === "BUTTON").map((c) => c.className);
  assert.deepEqual(kinds, ["ed", "rm"]);
  const ed = p.queue()[2].ed;
  assert.equal(ed.getAttribute("type"), null);
  assert.equal(ed.type, "button");
  assert.equal(ed.title, "Edit");
  assert.equal(ed.textContent, "", "an icon, no text");
  assert.match(ed.innerHTML, /#i-edit/);
  assert.equal(ed.getAttribute("aria-label"), "Edit note 3");
  const rm = p.queue()[2].rm;
  assert.equal(rm.title, "Delete");
  assert.match(rm.innerHTML, /#i-remove/);
  assert.equal(rm.getAttribute("aria-label"), "Remove note 3");
});

test("a click, Enter and a text selection on a queued note open that note", () => {
  const p = three();
  p.click(p.$("p2"));
  assert.equal(p.$("card-note").value, "two");
  assert.equal(p.text("card-add"), "Save note");
  assert.deepEqual(p.$("card").scrolls, [], "no scroll on a click on a block");
  p.key("Escape");
  p.key("Enter", { target: p.$("p1") });
  assert.equal(p.$("card-note").value, "one");
  assert.equal(p.text("card-add"), "Save note");
  p.key("Escape");
  const p2 = load();
  p2.select("Some words", p2.$("p1").childNodes[0]);
  p2.click(p2.$("p1"));
  p2.type("part");
  p2.clickButton("card-add");
  p2.select("Some words", p2.$("p1").childNodes[0]);
  p2.click(p2.$("p1"));
  assert.equal(p2.text("card-quote"), "Some words");
  assert.equal(p2.$("card-note").value, "part");
  assert.equal(p2.text("card-add"), "Save note");
});

test("a block with only a note for a text selection opens empty for a click", () => {
  const p = load();
  p.select("First", p.$("p1").childNodes[0]);
  p.click(p.$("p1"));
  p.type("part");
  p.clickButton("card-add");
  p.clearSelection();
  p.click(p.$("p1"));
  assert.equal(p.text("card-quote"), "First paragraph.");
  assert.equal(p.$("card-note").value, "");
  assert.equal(p.text("card-add"), "Add note");
  p.type("whole");
  p.clickButton("card-add");
  assert.deepEqual(p.queue().map((i) => [i.q, i.n]), [["First", "part"], ["First paragraph.", "whole"]]);
});

test("the label of the button is Add note again after the card edits nothing", () => {
  const p = three();
  assert.equal(p.text("card-add"), "Add note");
  edit(p, 0);
  p.key("Escape");
  p.click(p.$("empty"));
  assert.equal(p.text("card-add"), "Add note");
});

test("Save replaces the text in place: order, count and JSON stay right", () => {
  const p = three();
  edit(p, 1);
  p.type("  changed  ");
  assert.equal(p.text("send"), "Send 3 notes");
  p.clickButton("card-add");
  assert.equal(p.$("card").hidden, true);
  assert.deepEqual(p.queue().map((i) => [i.q, i.n]), [
    ["First paragraph.", "one"], ["Second paragraph.", "changed"], ["Child item", "three"],
  ]);
  assert.equal(p.text("send"), "Send 3 notes");
  assert.ok(noted(p, "p2"));
  p.clickButton("send");
  const notes = p.submits()[0].notes;
  assert.deepEqual(notes, [FIRST, { ...SECOND, note: "changed" }, THIRD]);
  assert.deepEqual(Object.keys(notes[1]), ["at", "quote", "note"]);
});

test("a note without a quote keeps its keys after an edit", () => {
  const p = load();
  p.add(p.$("empty"), "what is here?");
  edit(p, 0);
  assert.equal(p.text("card-quote"), "");
  p.type("changed");
  p.clickButton("card-add");
  p.clickButton("send");
  assert.deepEqual(p.submits()[0].notes, [{ at: "h2:A/code1", note: "changed" }]);
  assert.deepEqual(Object.keys(p.submits()[0].notes[0]), ["at", "note"]);
});

test("Ctrl+Enter saves the edited note", () => {
  const p = three();
  edit(p, 0);
  p.type("again");
  p.key("Enter", { ctrlKey: true, target: p.$("card-note") });
  assert.deepEqual(p.queue().map((i) => i.n), ["again", "two", "three"]);
});

test("Send with an open edit sends the new text once, at the old position", () => {
  const p = three();
  edit(p, 1);
  p.type("changed");
  assert.equal(p.text("send"), "Send 3 notes");
  p.clickButton("send");
  assert.deepEqual(p.submits(), [{ done: true, notes: [FIRST, { ...SECOND, note: "changed" }, THIRD] }]);
});

test("Send with an open edit and a blank text sends the old note", () => {
  const p = three();
  edit(p, 1);
  p.type("  ");
  assert.equal(p.text("send"), "Send 3 notes");
  p.clickButton("send");
  assert.deepEqual(p.submits(), [{ done: true, notes: [FIRST, SECOND, THIRD] }]);
});

test("the deadline with an open edit sends the new text once, a blank text the old note", () => {
  const p = load({ timeout: 30 });
  p.add(p.$("p1"), "one");
  p.add(p.$("p2"), "two");
  edit(p, 0);
  p.type("changed");
  p.advance(20000);
  assert.deepEqual(p.submits(), [{ done: false, notes: [{ ...FIRST, note: "changed" }, SECOND], previous: "one", draft: 0 }]);
  const q = load({ timeout: 30 });
  q.add(q.$("p1"), "one");
  edit(q, 0);
  q.type("");
  q.advance(20000);
  assert.deepEqual(q.submits(), [{ done: false, notes: [FIRST] }]);
});

test("opening another block commits the edited text in place", () => {
  const p = three();
  edit(p, 0);
  p.type("changed");
  p.click(p.$("p2"));
  assert.deepEqual(p.queue().map((i) => i.n), ["changed", "two", "three"]);
  assert.equal(p.$("card-note").value, "two");
  p.key("Escape");
  p.clickButton("send");
  assert.deepEqual(p.submits()[0].notes, [{ ...FIRST, note: "changed" }, SECOND, THIRD]);
});

test("Edit of another row commits the edited text in place", () => {
  const p = three();
  edit(p, 0);
  p.type("changed");
  edit(p, 2);
  assert.deepEqual(p.queue().map((i) => i.n), ["changed", "two", "three"]);
  assert.equal(p.$("card-note").value, "three");
  assert.equal(p.$("li2").nextSibling, null);
  assert.equal(p.$("card").parentNode, p.$("li2"));
});

test("a second click on the same block commits and opens the same note, without a duplicate", () => {
  const p = three();
  p.click(p.$("p2"));
  p.type("changed");
  p.click(p.$("p2"));
  assert.equal(p.queue().length, 3);
  assert.deepEqual(p.queue().map((i) => i.n), ["one", "changed", "three"]);
  assert.equal(p.$("card-note").value, "changed");
  assert.equal(p.text("send"), "Send 3 notes");
});

test("a second click on the block of a new started note makes one note, then edits it", () => {
  const p = load();
  p.click(p.$("p1"));
  p.type("started");
  p.click(p.$("p1"));
  assert.equal(p.queue().length, 1);
  assert.equal(p.$("card-note").value, "started");
  assert.equal(p.text("card-add"), "Save note");
  p.type("later");
  p.clickButton("card-add");
  assert.deepEqual(p.queue().map((i) => i.n), ["later"]);
});

test("Cancel, Escape and a blank Save keep the old note", () => {
  const p = three();
  edit(p, 1);
  p.type("dropped");
  p.clickButton("card-cancel");
  assert.equal(p.$("card").hidden, true);
  assert.deepEqual(p.queue().map((i) => i.n), ["one", "two", "three"]);
  edit(p, 1);
  p.type("dropped");
  const ev = p.key("Escape", { target: p.$("card-note") });
  assert.equal(ev.defaultPrevented, true);
  assert.equal(p.closes(), 0);
  assert.equal(p.$("confirm").hidden, true);
  assert.equal(p.$("card").hidden, true);
  assert.deepEqual(p.queue().map((i) => i.n), ["one", "two", "three"]);
  assert.equal(p.text("send"), "Send 3 notes");
  edit(p, 1);
  p.type("   ");
  p.clickButton("card-add");
  assert.equal(p.$("card").hidden, false, "the card stays open");
  assert.equal(p.focused(), p.$("card-note"));
  assert.deepEqual(p.queue().map((i) => i.n), ["one", "two", "three"]);
  p.clickButton("send");
  assert.deepEqual(p.submits()[0].notes, [FIRST, SECOND, THIRD]);
});

test("after Cancel a click on the block opens the old note, not the dropped text", () => {
  const p = three();
  edit(p, 1);
  p.type("dropped");
  p.clickButton("card-cancel");
  p.click(p.$("p2"));
  assert.equal(p.$("card-note").value, "two");
});

test("removing the edited note closes its card, and Send does not contain it", () => {
  const p = three();
  edit(p, 1);
  p.type("changed");
  remove(p, 1);
  assert.equal(p.$("card").hidden, true);
  assert.equal(p.$("card-note").value, "");
  assert.ok(!p.$("p2").classList.contains("card-here"));
  assert.ok(!noted(p, "p2"));
  assert.equal(p.text("send"), "Send 2 notes");
  p.clickButton("send");
  assert.deepEqual(p.submits()[0].notes, [FIRST, THIRD]);
});

test("removing another note keeps the open card and its text, and Save changes the right note", () => {
  const p = three();
  edit(p, 2);
  p.type("changed");
  remove(p, 0);
  assert.equal(p.$("card").hidden, false);
  assert.equal(p.$("card-note").value, "changed");
  assert.equal(p.text("send"), "Send 2 notes");
  p.clickButton("card-add");
  assert.deepEqual(p.queue().map((i) => i.n), ["two", "changed"]);
  p.clickButton("send");
  assert.deepEqual(p.submits()[0].notes, [SECOND, { ...THIRD, note: "changed" }]);
});

// ---- the top bar: number of notes, time left ----

test("the number of notes counts a started note, an added note and a removal", () => {
  const p = load();
  assert.equal(p.text("note-count"), "0 notes");
  p.click(p.$("p1"));
  assert.equal(p.text("note-count"), "0 notes", "an empty card is no note");
  p.type("one");
  assert.equal(p.text("note-count"), "1 note", "a started note counts");
  assert.equal(p.text("send"), "Send 1 note");
  p.clickButton("card-add");
  assert.equal(p.text("note-count"), "1 note");
  p.add(p.$("p2"), "two");
  assert.equal(p.text("note-count"), "2 notes");
  assert.equal(p.text("send"), "Send 2 notes");
  p.click(p.$("li2"));
  p.type("three");
  assert.equal(p.text("note-count"), "3 notes");
  p.clickButton("card-cancel");
  assert.equal(p.text("note-count"), "2 notes", "Cancel drops the started note");
  p.queue()[0].rm.listeners.click[0]();
  assert.equal(p.text("note-count"), "1 note");
  p.queue()[0].rm.listeners.click[0]();
  assert.equal(p.text("note-count"), "0 notes");
});

test("time left: 4:00 at the start with idle 240, then it counts down", () => {
  const p = load({ timeout: 600, idle: 240 });
  assert.equal(p.$("countdown").hidden, false);
  assert.equal(p.text("countdown-text"), "4:00 left");
  p.advance(500);
  assert.equal(p.text("countdown-text"), "4:00 left", "the seconds round up");
  p.advance(500);
  assert.equal(p.text("countdown-text"), "3:59 left");
  p.advance(59000);
  assert.equal(p.text("countdown-text"), "3:00 left");
  p.advance(1000);
  assert.equal(p.text("countdown-text"), "2:59 left");
});

test("time left: an activity sets it back to the idle time", () => {
  const p = load({ timeout: 600, idle: 240 });
  p.advance(100000);
  assert.equal(p.text("countdown-text"), "2:20 left");
  p.key("a");
  p.advance(500);
  assert.equal(p.text("countdown-text"), "4:00 left");
});

test("time left: the deadline is the nearer end, 10 s before the timeout", () => {
  const p = load({ timeout: 30, idle: 240 });
  assert.equal(p.text("countdown-text"), "0:20 left");
  p.advance(5000);
  assert.equal(p.text("countdown-text"), "0:15 left");
  p.key("a");
  p.advance(500);
  assert.equal(p.text("countdown-text"), "0:15 left", "an activity does not move the deadline");
  p.advance(20000);
  assert.equal(p.text("countdown-text"), "0:00 left");
  p.advance(5000);
  assert.equal(p.text("countdown-text"), "0:00 left", "never below zero");
});

test("time left: the deadline alone and an explicit zero", () => {
  const p = load({ timeout: 90, idle: null });
  assert.equal(p.text("countdown-text"), "1:20 left");
  const q = load({ timeout: 0, idle: 75 });
  assert.equal(q.submits().length, 1);
  q.advance(75000);
  assert.equal(q.text("countdown-text"), "0:00 left");
});

test("no time without a host, and ask expires immediately at zero", () => {
  const p = load({ host: false });
  assert.equal(p.$("countdown").hidden, true);
  assert.equal(p.text("countdown-text"), "");
  const q = load({ ask: true, timeout: 0 });
  assert.deepEqual(q.submits(), [{timeout:true,q1:[]}]);

});

test("the time left runs in the one interval of 500 ms", () => {
  const p = load();
  assert.equal(p.intervals.length, 1);
  assert.equal(p.intervals[0].ms, 500);
});

// ---- the time: pause, continue, restart ----

const icon = (p) => p.$("chip-icon").getAttribute("href");

test("a click on the chip does not add or reset time", () => {
  const p = load({ timeout: 600, idle: 240 });
  p.advance(100000);
  assert.equal(p.text("countdown-text"), "2:20 left");
  for (const target of [p.$("countdown"), p.$("countdown-text"), p.$("chip-icon")]) {
    p.chip(target);
    assert.equal(p.text("countdown-text"), "2:20 paused");
    p.chip(target);
    assert.equal(p.text("countdown-text"), "2:20 left", "the second click continues");
  }
  p.advance(500);
  assert.equal(p.text("countdown-text"), "2:20 left", "the seconds round up");
  assert.equal(p.dispatch(p.$("countdown"), "mousedown").defaultPrevented, true, "the focus stays in the note");
});

test("a pause stops the chip and the time left, and shows the paused look", () => {
  const p = load({ timeout: 600, idle: 240 });
  p.advance(48000);
  p.chip();
  assert.equal(p.text("countdown-text"), "3:12 paused");
  assert.ok(p.$("countdown").classList.contains("paused"));
  assert.equal(icon(p), "#i-pause");
  assert.equal(p.$("paused").hidden, false);
  p.advance(3600000);
  assert.equal(p.text("countdown-text"), "3:12 paused", "a pause has no end");
  assert.equal(p.submits().length, 0);
});

test("the time after the resume is the time at the pause", () => {
  const p = load({ timeout: 600, idle: 240 });
  p.advance(48000);
  p.chip();
  p.advance(100000);
  p.chip();
  assert.equal(p.text("countdown-text"), "3:12 left");
  assert.ok(!p.$("countdown").classList.contains("paused"));
  assert.equal(icon(p), "#i-clock");
  assert.equal(p.$("paused").hidden, true);
  p.advance(1000);
  assert.equal(p.text("countdown-text"), "3:11 left");
});

test("the notes are not sent at the deadline while paused, they are after the resume", () => {
  const p = load({ timeout: 30, idle: 240 });
  p.add(p.$("p1"), "one");
  p.advance(5000);
  p.chip();
  p.advance(100000);
  assert.equal(p.submits().length, 0);
  p.chip();
  p.advance(14500);
  assert.equal(p.submits().length, 0, "15 s were left at the pause");
  p.advance(500);
  assert.deepEqual(p.submits(), [{ done: false, notes: [FIRST] }]);
});

test("the idle time does not end while paused", () => {
  const p = load({ timeout: 600, idle: 10 });
  p.advance(5000);
  p.chip();
  p.advance(60000);
  assert.equal(p.submits().length, 0);
  p.chip();
  p.advance(4500);
  assert.equal(p.submits().length, 0);
  p.advance(500);
  assert.equal(p.submits().length, 1);
});

test("each change starts the countdown again: typing, add, save and delete", () => {
  const p = load({ timeout: 30, idle: 240 });
  const restarts = (what, act) => {
    p.advance(15000);
    assert.equal(p.text("countdown-text"), "0:05 left", what + ": before");
    act();
    p.advance(500);
    assert.equal(p.text("countdown-text"), "0:20 left", what);
  };
  p.click(p.$("p1"));
  restarts("typing", () => p.type("one"));
  restarts("add", () => p.clickButton("card-add"));
  edit(p, 0);
  restarts("typing in an edit", () => p.type("changed"));
  restarts("save", () => p.clickButton("card-add"));
  restarts("delete", () => p.queue()[0].rm.listeners.click[0]());
  p.advance(15000);
  p.key("a");
  p.dispatch(p.$("p2"), "mousedown");
  p.advance(500);
  assert.equal(p.text("countdown-text"), "0:04 left", "an activity is no change");
  assert.equal(p.submits().length, 0);
});

test("the hard limit is 600 s for a short timeout: a change does not move it, a pause does", () => {
  for (const pause of [0, 50000]) {
    const p = load({ timeout: 30, idle: 240 });
    p.click(p.$("p1"));
    let t = 0;
    const step = () => { p.type("t" + t); p.advance(10000); t += 10000; };
    while (t < 100000) { step(); }
    if (pause) { p.chip(); p.advance(pause); p.chip(); }
    while (t < 590000) { step(); }
    p.type("last");
    p.advance(9500);
    assert.equal(p.submits().length, 0, `pause ${pause}: before the limit`);
    p.advance(500);
    assert.deepEqual(p.submits(), [{ done: false, notes: [{ at: "h2:A/p1", quote: "First paragraph.", note: "last" }], draft: 0 }], `pause ${pause}`);
  }
});

test("Send and Escape work while paused", () => {
  const p = load({ timeout: 600, idle: 240 });
  p.add(p.$("p1"), "one");
  p.chip();
  p.clickButton("send");
  assert.deepEqual(p.submits(), [{ done: true, notes: [FIRST] }]);
  const q = load({ timeout: 600, idle: 240 });
  q.chip();
  q.key("Escape");
  assert.equal(q.closes(), 1);
  const r = load({ timeout: 600, idle: 240 });
  r.add(r.$("p1"), "one");
  r.chip();
  r.click(r.$("p2"));
  r.type("two");
  r.clickButton("card-add");
  assert.equal(r.queue().length, 2, "the notes work");
  assert.equal(r.text("countdown-text"), "4:00 paused", "a change while paused sets the full time");
});

test("a delayed timer tick cannot extend a round", () => {
  for (const action of [p => p.chip(), p => p.type("late")]) {
    const p = load({timeout:30});
    p.click(p.$("p1"));
    p.delay(20001);
    action(p);
    p.advance(500);
    assert.equal(p.submits().length, 1);
  }
});

test("cancel after recovery discards a draft and restores the original edit", () => {
  for (const saved of [false,true]) {
    const p = load({timeout:30});
    if (saved) p.add(p.$("p1"), "one");
    p.click(p.$("p1"));
    p.type("  unfinished  ");
    p.advance(20000);
    const q = load({kept:JSON.stringify(p.submits()[0])});
    assert.equal(q.$("card-note").value, "  unfinished  ");
    q.clickButton("card-cancel");
    assert.deepEqual(q.queue().map(r => r.n), saved ? ["one"] : []);
  }
});

test("switching cards saves and restarts, viewing a saved note needs no recovery", () => {
  const p = load({timeout:30});
  p.click(p.$("p1"));
  p.type("one");
  p.advance(19000);
  p.click(p.$("p2"));
  p.advance(1000);
  assert.equal(p.submits().length, 0);
  p.click(p.$("p1"));
  p.advance(19000);
  assert.deepEqual(p.submits(), [{done:false,notes:[FIRST]}]);
});

test("the kept notes come back, the started one in an open card", () => {
  const kept = { notes: [FIRST, SECOND, { at: "h2:gone", note: "lost" }], draft: 1, previous: "two" };
  const p = load({ kept: JSON.stringify(kept) });
  assert.deepEqual(p.queue().map((r) => r.n), ["one", "two"], "a note on a missing block is dropped");
  assert.equal(p.$("card").hidden, false);
  assert.equal(p.$("card-note").value, "two");
  assert.equal(p.text("card-add"), "Save note");
  assert.ok(p.$("p1").classList.contains("noted") && p.$("p2").classList.contains("noted"));
  p.clickButton("send");
  assert.deepEqual(p.submits(), [{ done: true, notes: [FIRST, SECOND] }]);
  const q = load({ kept: JSON.stringify({ notes: [FIRST] }) });
  assert.equal(q.$("card").hidden, true, "no draft: no open card");
  assert.equal(q.queue().length, 1);
  for (const bad of ["", "{", "[]", '{"notes":3}']) {
    const r = load({ kept: bad });
    assert.equal(r.queue().length, 0, `kept ${JSON.stringify(bad)}`);
  }
});

// ---- the ask page ----

test("ask: pause keeps the banner visible and stops expiry until resume", () => {
  const p = load({ask:true, timeout:2});
  p.chip();
  p.advance(5000);
  assert.equal(p.$("paused").hidden, false);
  assert.equal(p.submits().length, 0);
  p.chip();
  assert.equal(p.$("paused").hidden, true);
  p.advance(2000);
  assert.equal(p.submits().length, 1);
});

test("ask: the chip counts down, a click pauses and continues", () => {
  const p = load({ ask: true, timeout: 90 });
  assert.equal(p.$("countdown").hidden, false);
  assert.equal(p.text("countdown-text"), "1:30 left");
  p.advance(20000);
  p.chip();
  assert.equal(p.text("countdown-text"), "1:10 paused");
  assert.equal(p.$("paused").hidden, false);
  p.advance(600000);
  assert.equal(p.submits().length, 0, "no send while paused");
  p.chip();
  assert.equal(p.text("countdown-text"), "1:10 left");
});

test("ask: at the end of the time the page sends a timeout value with the answer", () => {
  const p = load({ ask: true, timeout: 90 });
  p.$("q1-b").checked = true;
  p.dispatch(p.$("q1-b"), "change");
  p.type("  half a thought ", "note");
  p.advance(89500);
  assert.equal(p.submits().length, 0);
  p.advance(500);
  assert.deepEqual(p.submits(), [{ timeout: true, q1: ["b"], note: "  half a thought " }]);
  p.advance(10000);
  assert.equal(p.submits().length, 1, "once");
  const q = load({ ask: true, timeout: 90 });
  q.advance(90000);
  assert.deepEqual(q.submits(), [{ timeout: true, q1: [] }]);
});

test("ask: typing in the note starts the countdown again, a radio does not", () => {
  const p = load({ ask: true, timeout: 90 });
  p.advance(60000);
  p.type("x", "note");
  p.advance(500);
  assert.equal(p.text("countdown-text"), "1:30 left");
  p.advance(20000);
  p.$("q1-a").checked = true;
  p.dispatch(p.$("q1-a"), "click");
  p.advance(500);
  assert.equal(p.text("countdown-text"), "1:09 left");
});

test("ask: a restart respects both hard limits", () => {
  for (const timeout of [120,900]) {
    const p = load({ask:true,timeout});
    for (let t=0;t<Math.max(600,timeout);t+=100) {
      p.type("test","note");
      assert.equal(p.submits().length,0);
      p.advance(100000);
    }
    assert.equal(p.submits().length,1);
  }
});

test("ask: Send and Escape work while paused", () => {
  const p = load({ ask: true, timeout: 90 });
  p.chip();
  p.type("yes", "note");
  p.clickButton("send");
  assert.deepEqual(p.submits(), [{ q1: [], note: "yes" }]);
  const q = load({ ask: true, timeout: 90 });
  q.chip();
  q.key("Escape");
  assert.equal(q.closes(), 1);
});

test("ask: the kept answer is filled in again", () => {
  const p = load({ ask: true, kept: JSON.stringify({ q1: ["b"], note: "kept text" }) });
  assert.deepEqual([p.$("q1-a").checked, p.$("q1-b").checked], [false, true]);
  assert.equal(p.$("note").value, "kept text");
  assert.equal(p.$("send").disabled, false);
  const q = load({ ask: true });
  assert.equal(q.$("note").value, "");
  assert.equal(q.$("send").disabled, true);
});

test("ask: without a host there is no chip and no deadline", () => {
  const p = load({ ask: true, host: false, timeout: 3 });
  assert.equal(p.$("countdown").hidden, true);
  assert.equal(p.intervals.length, 0);
});

// ---- the ask page with several questions ----

const SEVERAL = { q1: "radio", q2: "checkbox", q3: "radio" };

// A click of the mouse on a card, as a browser does it: the press, the new state, then the
// events `click` and `change`. A click on the selected radio fires no `change`.
function pick(p, id) {
  const input = p.$(id);
  p.dispatch(p.$(`card-${id}`), "pointerdown");
  const before = input.checked;
  if (input.type === "radio") {
    p.doc.querySelectorAll("input").forEach((i) => { if (i.name === input.name) { i.checked = i === input; } });
  } else {
    input.checked = !before;
  }
  p.dispatch(input, "click");
  if (input.type === "checkbox" || !before) { p.dispatch(input, "change"); }
}

test("ask several: Send needs 1 selection or a note, and sends a list for each question", () => {
  const p = load({ ask: true, questions: SEVERAL });
  assert.equal(p.$("send").disabled, true);
  p.type("only a note", "note");
  assert.equal(p.$("send").disabled, false, "a note is enough");
  p.type("  ", "note");
  assert.equal(p.$("send").disabled, true, "a blank note is not enough");
  pick(p, "q2-b");
  pick(p, "q2-a");
  assert.equal(p.$("send").disabled, false, "1 answered question is enough");
  p.clickButton("send");
  assert.deepEqual(p.submits(), [{ q1: [], q2: ["a", "b"], q3: [] }]);
});

test("ask several: the button counts the answered questions, with 1 question it stays Send", () => {
  const p = load({ ask: true, questions: SEVERAL });
  assert.equal(p.text("send"), "Send (0 of 3 answered)");
  pick(p, "q1-a");
  assert.equal(p.text("send"), "Send (1 of 3 answered)");
  pick(p, "q1-b");
  assert.equal(p.text("send"), "Send (1 of 3 answered)", "the same question counts once");
  pick(p, "q2-a");
  pick(p, "q3-b");
  assert.equal(p.text("send"), "Send (3 of 3 answered)");
  pick(p, "q2-a");
  assert.equal(p.text("send"), "Send (2 of 3 answered)");
  const one = load({ ask: true });
  const label = one.text("send");
  pick(one, "q1-a");
  assert.equal(one.text("send"), label, "page.js does not write the button of 1 question");
});

test("ask several: a selection starts the countdown again, with 1 question it does not", () => {
  const p = load({ ask: true, timeout: 90, questions: SEVERAL });
  for (const id of ["q1-a", "q2-b", "q2-b", "q1-a"]) {
    p.advance(60000);
    pick(p, id);
    p.advance(500);
    assert.equal(p.text("countdown-text"), "1:30 left", id);
  }
  p.advance(90000);
  assert.deepEqual(p.submits(), [{ timeout: true, q1: [], q2: [], q3: [] }]);
  const one = load({ ask: true, timeout: 90 });
  one.advance(20000);
  pick(one, "q1-a");
  one.advance(500);
  assert.equal(one.text("countdown-text"), "1:10 left");
});

test("ask several: a click on the selected card clears only its question", () => {
  const p = load({ ask: true, questions: SEVERAL });
  pick(p, "q1-a");
  pick(p, "q3-a");
  pick(p, "q1-a");
  assert.equal(p.$("q1-a").checked, false);
  assert.equal(p.$("q3-a").checked, true);
  assert.equal(p.text("send"), "Send (1 of 3 answered)");
  pick(p, "q3-a");
  assert.equal(p.$("send").disabled, true);
});

test("ask several: the kept selections of all questions and the note are filled in again", () => {
  const kept = JSON.stringify({ q1: ["b"], q2: ["a", "b"], q3: [], note: "kept text" });
  const p = load({ ask: true, questions: SEVERAL, kept });
  const checked = p.doc.querySelectorAll("input").filter((i) => i.checked).map((i) => i.id);
  assert.deepEqual(checked, ["q1-b", "q2-a", "q2-b"]);
  assert.equal(p.$("note").value, "kept text");
  assert.equal(p.text("send"), "Send (2 of 3 answered)");
  p.clickButton("send");
  assert.deepEqual(p.submits(), [{ q1: ["b"], q2: ["a", "b"], q3: [], note: "kept text" }]);
});

// ---- the button of a section, the name of the section, the icon ----

test("the button of a section opens the card at its heading, not with an old selection", () => {
  const p = load();
  p.select("old selection", p.$("p1").childNodes[0]);
  p.mouseup(p.$("mk"));
  assert.equal(p.$("card").hidden, true, "the mouseup of the button starts nothing");
  p.run0();
  assert.equal(p.$("card").hidden, true);
  const ev = p.dispatch(p.$("mk"), "click");
  assert.equal(ev.defaultPrevented, false);
  assert.equal(p.$("card").hidden, false);
  assert.equal(p.$("head").nextSibling, p.$("card"));
  assert.equal(p.text("card-quote"), "A");
  assert.ok(p.$("head").classList.contains("card-here"));
  assert.equal(p.focused(), p.$("card-note"));
});

test("a click on the icon of the button counts as a click on the button", () => {
  const p = load();
  const icon = { closest: (sel) => p.$("mk").closest(sel), tagName: "svg" };
  p.dispatch(p.$("mk"), "click", { target: icon });
  assert.equal(p.text("card-quote"), "A");
});

test("the button of a section without a name opens its first block", () => {
  const p = load();
  p.dispatch(p.$("mk2"), "click");
  assert.equal(p.text("card-quote"), "Intro text.");
  assert.equal(p.$("p3").nextSibling, p.$("card"));
});

test("the button of a section without a block does nothing", () => {
  const p = load();
  p.dispatch(p.$("mk3"), "click");
  assert.equal(p.$("card").hidden, true);
  p.click(p.$("p1"));
  p.dispatch(p.$("mk3"), "click");
  assert.equal(p.text("card-quote"), "First paragraph.", "the open card stays");
});

test("a second click on the button edits the note of the heading", () => {
  const p = load();
  p.dispatch(p.$("mk"), "click");
  p.type("heading note");
  p.clickButton("card-add");
  p.dispatch(p.$("mk"), "click");
  assert.equal(p.$("card-note").value, "heading note");
  assert.equal(p.text("card-add"), "Save note");
});

test("the card shows the name of the section, and not when it equals the quote", () => {
  const p = load();
  p.click(p.$("p1"));
  assert.equal(p.text("card-at"), "A");
  assert.equal(p.text("card-quote"), "First paragraph.");
  p.click(p.$("head"));
  assert.equal(p.text("card-at"), "", "the heading is the section");
  p.click(p.$("p3"));
  assert.equal(p.text("card-at"), "", "a section without a name");
  p.click(p.$("empty"));
  assert.equal(p.text("card-at"), "A");
  assert.equal(p.text("card-quote"), "");
});

test("the placeholder names the quote, or asks for a note", () => {
  const p = load();
  p.click(p.$("p1"));
  assert.equal(p.$("card-note").placeholder, "Write a note on “First paragraph.”…");
  p.click(p.$("empty"));
  assert.equal(p.$("card-note").placeholder, "Write a note…");
  p.select("two words", p.$("p2").childNodes[0]);
  p.click(p.$("p2"));
  assert.equal(p.$("card-note").placeholder, "Write a note on “two words”…");
});

test("a row has the icon, the name of the section, the quote and the note", () => {
  const p = load();
  p.add(p.$("p1"), "whole block");
  p.select("switch", p.$("p2").childNodes[0]);
  p.add(p.$("p2"), "selection");
  p.clearSelection();
  p.add(p.$("p3"), "no section name");
  const rows = p.queue();
  assert.deepEqual(rows.map((r) => r.label), ["A", "A", null]);
  assert.deepEqual(rows.map((r) => r.q), ["First paragraph.", "switch", "Intro text."]);
  assert.match(rows[0].icon, /#i-note/, "the quote is the text of the block");
  assert.match(rows[1].icon, /#i-quote/, "a text selection");
  assert.match(rows[2].icon, /#i-note/);
  const li = p.$("queue").children[2];
  assert.deepEqual(li.children.map((c) => c.className), ["text", "ed", "rm"]);
});

test("a row for the heading has no quote, and a block without text has none too", () => {
  const p = load();
  p.dispatch(p.$("mk"), "click");
  p.type("about the heading");
  p.clickButton("card-add");
  p.add(p.$("empty"), "what is here?");
  const rows = p.queue();
  assert.deepEqual(rows.map((r) => [r.label, r.q, r.n]), [
    ["A", null, "about the heading"],
    ["A", null, "what is here?"],
  ]);
  p.clickButton("send");
  assert.deepEqual(p.submits()[0].notes, [
    { at: "h2:A", quote: "A", note: "about the heading" },
    { at: "h2:A/code1", note: "what is here?" },
  ]);
});

// ---- diagrams ----

const FLOW = "h2:Flow/diagram1";
const dots = (p) => p.$("svg").children.filter((c) => c.classList.contains("dot"));
const dot = (d) => ({ cx: Number(d.getAttribute("cx")), cy: Number(d.getAttribute("cy")), r: d.getAttribute("r"), fill: d.getAttribute("fill") });
const has = (p, id, cls) => p.$(id).classList.contains(cls);

for (const [kind,id,quote] of [["gantt","plan","Plan"],["timeline","1:Week 1","Week 1 Collect feedback Choose scope"]]) {
  test("schedule block "+kind, () => {
    const p=load({diagram:true});
    p.$("dg").setAttribute("data-q",kind+" title Release");
    p.add(p.$("svg"),"whole");
    p.clickButton("send");
    assert.deepEqual(p.submits()[0].notes,[{at:FLOW,quote:kind+" title Release",note:"whole"}]);
  });
  test("schedule node "+kind, () => {
    const p=load({diagram:true});
    const at=FLOW+"/node:"+id;
    p.$("a").setAttribute("data-at",at);
    p.$("a").setAttribute("data-q",quote);
    p.add(p.$("a-text"),"check");
    assert.equal(dots(p).length,1);
    p.clickButton("send");
    assert.deepEqual(p.submits()[0].notes,[{at,quote,note:"check"}]);
  });
}

test("diagram: a click on a node opens the card below the diagram, with the label", () => {
  const p = load({ diagram: true });
  for (const id of ["a-shape", "a-text"]) {
    p.click(p.$(id));
    assert.equal(p.$("dg").nextSibling, p.$("card"), "the card goes after the diagram block");
    assert.equal(p.text("card-quote"), "Plan", id);
    assert.equal(p.text("card-at"), "Flow");
    assert.ok(has(p, "a", "card-here"), "the group of the open node has the class of the card");
    assert.ok(!has(p, "b", "card-here") && !has(p, "a-shape", "card-here"));
    assert.equal(dots(p).length, 0, "an open card gives no dot");
    p.clickButton("card-cancel");
    assert.ok(!has(p, "a", "card-here"));
  }
});

test("diagram: each part of an edge opens the same edge, with its label as the quote", () => {
  const p = load({ diagram: true });
  for (const id of ["edge-hit", "edge-path", "label-bg", "label-text"]) {
    p.click(p.$(id));
    assert.equal(p.text("card-quote"), "notes", id);
    assert.deepEqual(["edge", "label-bg", "label"].map((x) => has(p, x, "card-here")), [true, true, true], id);
    assert.ok(!has(p, "a", "card-here"), id);
  }
  p.type("one note");
  p.clickButton("card-add");
  p.click(p.$("label-text"));
  assert.equal(p.$("card-note").value, "one note", "the label edits the note of the edge");
});

test("diagram: the 2 boxes of a node are 1 node", () => {
  const p = load({ diagram: true });
  p.add(p.$("b-text"), "on the foot box");
  assert.ok(has(p, "b", "noted"), "the first box stands for the node");
  assert.ok(!has(p, "b2", "noted"));
  assert.equal(dots(p).length, 1);
  assert.deepEqual(dot(dots(p)[0]), { cx: 90, cy: 120, r: "4", fill: "var(--acc)" });
  p.click(p.$("b-shape"));
  assert.equal(p.$("card-note").value, "on the foot box");
  assert.deepEqual(["b", "b2"].map((id) => has(p, id, "card-here")), [true, true]);
  assert.ok(!has(p, "a", "card-here") && !has(p, "bg", "card-here") && !has(p, "arrowhead", "card-here"));
});

test("diagram: a queued note gives a dot, Remove of the last note takes it away", () => {
  const p = load({ diagram: true });
  p.add(p.$("a-shape"), "node note");
  p.add(p.$("edge-path"), "edge note");
  const [node, edge] = dots(p);
  assert.deepEqual(dot(node), { cx: 90, cy: 10, r: "4", fill: "var(--acc)" }, "top right corner of the box");
  assert.deepEqual(dot(edge), { cx: 50, cy: 80, r: "4", fill: "var(--acc)" }, "middle of the path");
  assert.equal(node.namespaceURI, SVG);
  assert.ok(has(p, "a", "noted") && has(p, "edge", "noted"), "the section gets its colored line");
  // A second note on the same node keeps 1 dot.
  p.select("Plan", p.$("a-text").childNodes[0]);
  p.click(p.$("a-text"));
  assert.equal(p.$("card-note").value, "node note", "a selection in a diagram counts as a click");
  p.clearSelection();
  p.clickButton("card-cancel");
  p.queue()[0].rm.listeners.click[0]();
  assert.deepEqual(dots(p), [edge], "the dot of the node goes, the dot of the edge stays");
  assert.ok(!has(p, "a", "noted"));
  p.clickButton("send");
  assert.deepEqual(p.submits()[0].notes, [{ at: FLOW + "/edge:A->B", quote: "notes", note: "edge note" }]);
});

test("diagram: a click on a dot acts on its node", () => {
  const p = load({ diagram: true });
  p.add(p.$("a-shape"), "node note");
  const [node] = dots(p);
  p.click(node);
  assert.equal(p.$("card").hidden, false);
  assert.equal(p.text("card-quote"), "Plan");
  assert.equal(p.$("card-note").value, "node note", "the card edits the queued note");
  p.dispatch(node, "mouseover");
  assert.ok(has(p, "a", "hov"), "the pointer on the dot is on the node");
});

test("diagram: the free area and the section button give a note on the whole diagram, without a dot", () => {
  const p = load({ diagram: true });
  for (const id of ["bg", "svg", "lang"]) {
    p.click(p.$(id));
    assert.equal(p.text("card-quote"), "flowchart TD A[Plan] -->|notes| B[Fix]", id);
    assert.ok(has(p, "dg", "card-here"), id);
  }
  p.dispatch(p.$("mk4"), "click");
  assert.ok(has(p, "dg", "card-here"), "the diagram is the first block of its section");
  p.type("whole");
  p.clickButton("card-add");
  assert.ok(has(p, "dg", "noted"));
  assert.equal(dots(p).length, 0);
  p.clickButton("send");
  assert.deepEqual(p.submits()[0].notes, [{ at: FLOW, quote: "flowchart TD A[Plan] -->|notes| B[Fix]", note: "whole" }]);
});

test("diagram: a discussion opens nothing and gives no dot", () => {
  const p = load({ diagram: true });
  p.click(p.$("dg-discussion-q"));
  assert.equal(p.$("card").hidden, true);
  assert.equal(dots(p).length, 0);
});

test("diagram: the node under the pointer lights up, and only that node", () => {
  const p = load({ diagram: true });
  p.dispatch(p.$("a-text"), "mouseover");
  assert.ok(has(p, "a", "hov"), "the label is a part of the node");
  assert.ok(!has(p, "b", "hov") && !has(p, "a-shape", "hov"));
  p.dispatch(p.$("b-foot"), "mouseover");
  assert.ok(!has(p, "a", "hov"));
  assert.deepEqual(["b", "b2"].map((id) => has(p, id, "hov")), [true, true]);
  p.dispatch(p.$("label-text"), "mouseover");
  assert.ok(!has(p, "b", "hov"), "an edge does not light up a node");
  assert.ok(has(p, "edge", "hov"), "the label is a part of the edge");
  p.dispatch(p.$("bg"), "mouseover");
  assert.ok(!has(p, "edge", "hov"), "the free area lights up nothing");
  p.dispatch(p.$("a-shape"), "mouseover");
  p.dispatch(p.$("after"), "mouseover");
  assert.ok(!has(p, "a", "hov"));
});

test("diagram: the rows of the queue show the label, Send gives the address and the quote", () => {
  const p = load({ diagram: true });
  p.add(p.$("a-shape"), "node note");
  p.add(p.$("label-bg"), "edge note");
  assert.deepEqual(p.queue().map((r) => [r.label, r.q, r.n]), [
    ["Flow", "Plan", "node note"],
    ["Flow", "notes", "edge note"],
  ]);
  p.queue()[0].ed.listeners.click[0]();
  assert.ok(has(p, "a", "card-here"), "Edit opens the card on the node");
  p.clickButton("send");
  assert.deepEqual(p.submits()[0].notes, [
    { at: FLOW + "/node:A", quote: "Plan", note: "node note" },
    { at: FLOW + "/edge:A->B", quote: "notes", note: "edge note" },
  ]);
});

test("the page fits the panel (watchSize runs)", () => {
  const p = load();
  assert.ok(p.calls.some((c) => c.cmd === "tree"));
});

// ---- the theme menu of bridge.js ----

const KEY = "nitpickrs.theme";
const MODES = [["System", null], ["Light", "light"], ["Dark", "dark"]];
const theme = (p) => p.doc.documentElement.getAttribute("data-theme");
// The gear, the list and the 3 items in the slot `#theme` of the top bar. The ids "gear" and
// "item-<name>" let `clickButton` find them.
function menuOf(p) {
  const [gear, list] = p.$("theme").children;
  gear.id = "gear";
  list.children.forEach((b) => { b.id = "item-" + b.textContent; });
  return { gear, list, items: list.children };
}
const checked = (m) => m.items.map((b) => b.getAttribute("aria-checked"));

test("the bridge builds the theme menu in the slot of the top bar, closed", () => {
  const p = load();
  const m = menuOf(p);
  assert.equal(m.gear.getAttribute("aria-haspopup"), "menu");
  assert.equal(m.gear.getAttribute("aria-expanded"), "false");
  assert.equal(m.list.getAttribute("role"), "menu");
  assert.equal(m.list.hidden, true);
  assert.deepEqual(m.items.map((b) => [b.getAttribute("role"), b.textContent]),
    [["menuitemradio", "System"], ["menuitemradio", "Light"], ["menuitemradio", "Dark"]]);
  assert.equal(theme(p), null, "System is the default");
});

for (const [name, value] of MODES) {
  test(`theme ${name}: an item click sets data-theme and keeps the queue and the open card`, () => {
    const other = value === "dark" ? "light" : "dark";
    const storage = { [KEY]: other };
    const p = load({ storage });
    assert.equal(theme(p), other, "the stored choice applies at start");
    p.add(p.$("p1"), "first");
    p.click(p.$("p2"));
    p.type("draft");
    const queue = p.queue();
    const m = menuOf(p);
    p.click(m.gear);
    p.clickButton("gear");
    assert.equal(m.list.hidden, false);
    assert.equal(m.gear.getAttribute("aria-expanded"), "true");
    assert.deepEqual(checked(m), MODES.map(([, v]) => String(v === other)));
    assert.equal(p.focused(), m.items[MODES.findIndex(([, v]) => v === other)]);
    const item = m.items[MODES.findIndex(([n]) => n === name)];
    p.click(item);
    p.clickButton(item.id);
    assert.equal(theme(p), value);
    assert.equal(storage[KEY], value || "");
    assert.equal(m.list.hidden, true, "a choice closes the menu");
    assert.equal(p.focused(), m.gear);
    assert.deepEqual(p.queue(), queue, "the queue is the same");
    assert.equal(p.$("card").hidden, false, "the card stays open");
    assert.equal(p.$("p2").nextSibling, p.$("card"));
    assert.equal(p.$("card-note").value, "draft");
    p.clickButton("gear");
    assert.deepEqual(checked(m), MODES.map(([n]) => String(n === name)), "aria-checked follows the choice");
    assert.deepEqual(p.submits(), []);
  });

  test(`theme ${name}: a stored choice applies at start`, () => {
    const p = load({ storage: { [KEY]: value || "" } });
    assert.equal(theme(p), value);
    const m = menuOf(p);
    p.clickButton("gear");
    assert.deepEqual(checked(m), MODES.map(([n]) => String(n === name)));
  });

  for (const storage of ["missing", "throws", "full"]) {
    test(`theme ${name}: a ${storage} localStorage does not break the page`, () => {
      const p = load({ storage });
      assert.equal(theme(p), null);
      const m = menuOf(p);
      p.clickButton("gear");
      p.clickButton("item-" + name);
      assert.equal(theme(p), value);
      assert.equal(m.list.hidden, true);
      p.add(p.$("p1"), "still works");
      assert.equal(p.queue().length, 1);
    });
  }

  test(`theme ${name}: Escape closes the menu first, then the card, then asks, then closes`, () => {
    const p = load({ storage: { [KEY]: value || "" } });
    p.add(p.$("p1"), "first");
    p.click(p.$("p2"));
    const m = menuOf(p);
    p.clickButton("gear");
    const ev = p.key("Escape", { target: p.focused() });
    assert.ok(ev.defaultPrevented);
    assert.equal(m.list.hidden, true, "the menu takes the first Escape");
    assert.equal(p.$("card").hidden, false, "the card stays open");
    assert.equal(p.focused(), m.gear);
    p.key("Escape");
    assert.equal(p.$("card").hidden, true);
    p.key("Escape");
    assert.equal(p.$("confirm").hidden, false);
    assert.equal(p.closes(), 0);
    p.clickButton("gear");
    p.key("Escape");
    assert.equal(p.closes(), 0, "the menu takes the Escape, not the confirm step");
    assert.equal(p.$("confirm").hidden, false);
    p.key("Escape");
    assert.equal(p.closes(), 1);
    assert.equal(theme(p), value, "Escape keeps the theme");
  });
}

test("diagram: each theme keeps the addresses, the dots of queued notes and the hover", () => {
  const p = load({ diagram: true });
  p.add(p.$("a-shape"), "node note");
  p.add(p.$("edge-path"), "edge note");
  const addresses = () => p.$("svg").querySelectorAll("[data-at]").map((x) => x.getAttribute("data-at"));
  const before = { at: addresses(), dots: dots(p).map(dot) };
  const m = menuOf(p);
  for (const [name, value] of MODES) {
    p.clickButton("gear");
    p.clickButton("item-" + name);
    assert.equal(theme(p), value);
    assert.deepEqual(addresses(), before.at, name);
    assert.deepEqual(dots(p).map(dot), before.dots, name);
    assert.ok(has(p, "a", "noted") && has(p, "edge", "noted"), name);
    p.dispatch(p.$("label-text"), "mouseover");
    assert.ok(has(p, "edge", "hov") && has(p, "label", "hov"), name);
    p.dispatch(p.$("a-text"), "mouseover");
    assert.ok(has(p, "a", "hov") && !has(p, "edge", "hov"), name);
  }
  assert.equal(m.list.hidden, true);
});

test("a click on the gear opens no card and leaves an open card alone", () => {
  const p = load();
  const m = menuOf(p);
  p.click(m.gear);
  p.clickButton("gear");
  assert.equal(p.$("card").hidden, true, "the gear opens no card");
  assert.equal(m.list.hidden, false);
  p.clickButton("gear");
  assert.equal(m.list.hidden, true, "a second click closes the menu");
  p.click(p.$("p1"));
  p.click(m.gear);
  p.clickButton("gear");
  assert.equal(p.$("card").hidden, false);
  assert.equal(p.$("p1").nextSibling, p.$("card"));
});

test("a click outside the menu closes it, a click inside does not", () => {
  const p = load();
  const m = menuOf(p);
  p.clickButton("gear");
  p.dispatch(m.list, "click");
  assert.equal(m.list.hidden, false);
  p.dispatch(p.$("p1"), "click");
  assert.equal(m.list.hidden, true);
  assert.equal(theme(p), null);
});

test("the arrow keys move the focus in the menu, with a wrap", () => {
  const p = load();
  const m = menuOf(p);
  p.clickButton("gear");
  assert.equal(p.focused(), m.items[0]);
  const ev = p.key("ArrowDown", { target: m.items[0] });
  assert.ok(ev.defaultPrevented);
  assert.equal(p.focused(), m.items[1]);
  p.key("ArrowDown", { target: m.items[1] });
  p.key("ArrowDown", { target: m.items[2] });
  assert.equal(p.focused(), m.items[0]);
  p.key("ArrowUp", { target: m.items[0] });
  assert.equal(p.focused(), m.items[2]);
});

test("the menu moves the focus without a scroll, the card note still scrolls", () => {
  const p = load();
  const m = menuOf(p);
  p.click(p.$("p1"));
  const before = focusScrolls;
  assert.ok(before > 0, "the focus of the card note scrolls to the card");
  p.clickButton("gear");
  p.key("ArrowDown", { target: m.items[0] });
  p.key("Escape", { target: p.focused() });
  p.clickButton("gear");
  p.clickButton("item-Dark");
  assert.equal(p.focused(), m.gear);
  assert.equal(focusScrolls, before, "a focus of the menu scrolled the page");
});

test("an unknown stored value is System", () => {
  const p = load({ storage: { [KEY]: "blue" } });
  assert.equal(theme(p), null);
});

(async () => {
  let failed = 0;
  const selected = cases.filter(([name]) => !process.argv[5] || new RegExp(process.argv[5]).test(name));
  assert.ok(selected.length, "no matching scenario");
  for (const [name, fn] of selected) {
    try {
      await fn();
    } catch (e) {
      failed += 1;
      console.error(`FAIL ${name}: ${e.message}`);
    }
  }
  console.error(`${selected.length - failed}/${selected.length} cases passed`);
  process.exit(failed === 0 ? 0 : 1);
})();
