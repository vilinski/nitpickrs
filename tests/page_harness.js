// Runs bridge.js with blocks.js in a small fake plan and checks which block a click opens.
// With `ask: true` it runs bridge.js and page.js in a fake ask page.
// Usage: node page_harness.js <assets folder> [pattern]. The pattern selects the cases by name.
// The fake has a tree with events that bubble, a host, a clock, timers and a selection.
// Exit code 0 when all cases pass.
"use strict";
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const vm = require("node:vm");

const [bridgeJs, blocksJs, askJs] = ["bridge.js", "blocks.js", "page.js"]
  .map((f) => fs.readFileSync(path.join(process.argv[2], f), "utf8"));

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
  // A focus without `preventScroll` scrolls the page: the fake counts it.
  focus(o) {
    this.doc.activeElement = this;
    if (!(o && o.preventScroll)) { this.doc.scrolled += 1; }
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
// `mode` ("ok" or "reject": the answer of submit requests).
// `diagram` adds the section "Flow" with a flowchart, as `diagram()` builds it.
// `storage` is the object behind localStorage, "missing" (no localStorage), "throws" (each
// access throws) or "full" (setItem throws). `kept` is the text of data-kept.
// `ask` loads the ask page: the options a and b, the note, Send and the time, with page.js.
// `questions` maps the input name of each question of that page to its input type.
function load({ host = true, timeout = 90, mode = "ok", diagram: withDiagram = false, storage = {}, tasks = false, kept = null, ask = false, questions = { q1: "radio" } } = {}) {
  const doc = { activeElement: null, listeners: {}, parentNode: null, scrolled: 0 };
  const e = (tag, attrs, kids) => make(doc, tag, attrs, kids);
  const para = (id, at, q, kids) => e("p", { id, "data-at": at, "data-q": q, tabindex: "0" }, kids);
  const link = e("a", { id: "link", href: "https://example.com" }, ["a link"]);
  const discussion = e("details", { id: "discussion", "data-at": "h2:A/d1", "data-q": "old quote" }, [
    e("span", { id: "discussion-q" }, ["old quote"]),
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
  const chip = e("button", { id: "countdown", hidden: true }, [
    e("svg", {}, [e("use", { id: "chip-icon", href: "#i-clock" })]), e("span", { id: "countdown-text" }),
  ]);
  const paused = e("div", { id: "paused", hidden: true });
  const top = e("header", { class: "top-bar" }, [
    e("span", { id: "theme" }),
  ]);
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
  const main = ask ? askMain() : e("main", {}, [top, docEl]);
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
  for (const source of [bridgeJs, ask ? askJs : blocksJs]) { vm.runInContext(source, ctx); }
  // The field stands for the field of live.js: each pick moves it to the place of its block.
  const field = e("div", { id: "field", class: "talk" }, [e("textarea", { id: "input" })]);
  const opened = [];
  const blocks = ask ? null : vm.runInContext("blocks", ctx);
  if (blocks) {
    blocks.watch((block, text) => {
      opened.push([block.getAttribute("data-at"), text]);
      blocks.place(field, block);
    });
  }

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
    $: byId, doc, calls, submits, dispatch, intervals, blocks, field, opened,
    closes: () => calls.filter((c) => c.cmd === "session.overlay.close").length,
    run0: () => { timeouts.splice(0).forEach((fn) => fn()); },
    mouseup(el) { return dispatch(el, "mouseup"); },
    click(el) { dispatch(el, "mouseup"); p.run0(); },
    clickButton(id) { dispatch(byId(id), "click"); },
    select(text, start) { selection.text = text; selection.start = start; },
    clearSelection() { selection.text = ""; selection.start = null; },
    key(key, props = {}) { return dispatch(props.target || body, "keydown", { key, ...props }); },
    type(text, id) { byId(id).value = text; dispatch(byId(id), "input"); },
    // A press of the mouse on the time and its click: a pause or a resume.
    chip(target = byId("countdown")) { dispatch(target, "mousedown"); dispatch(target, "click"); },
    delay(ms) { clock.t += ms; },
    advance(ms) {
      for (let left = ms; left > 0; left -= 500) {
        clock.t += 500;
        intervals.forEach((i) => i.fn());
      }
    },
    text: (id) => byId(id).textContent,
    focused: () => doc.activeElement,
  };
  return p;
}

// ---- the cases ----

const cases = [];
const test = (name, fn) => cases.push([name, fn]);


// ---- which block a click, a selection and the button of a section open ----

test("a click opens its block, also on an element inside it", () => {
  const p = load();
  p.mouseup(p.$("p1"));
  assert.deepEqual(p.opened, [], "the pick waits for the timer");
  p.run0();
  assert.deepEqual(p.opened, [["h2:A/p1", undefined]]);
  assert.equal(p.$("p1").nextSibling, p.field);
  p.click(p.$("li1-text"));
  assert.deepEqual(p.opened[1], ["h2:A/li1", undefined]);
});

test("the field of a list item goes before its nested list, or at its end", () => {
  const p = load();
  p.click(p.$("li1"));
  assert.equal(p.field.parentNode, p.$("li1"));
  assert.equal(p.field.nextSibling, p.$("nested"));
  p.click(p.$("li2"));
  assert.equal(p.field.parentNode, p.$("li2"));
  assert.equal(p.field.nextSibling, null);
});

test("a click on a task item or on its box opens the item, and the box stays", () => {
  const p = load({ tasks: true });
  p.click(p.$("task4"));
  p.click(p.$("box4"));
  p.dispatch(p.$("box4"), "click");
  p.click(p.$("box3"));
  assert.deepEqual(p.opened.map(([at]) => at), ["h2:A/li4", "h2:A/li4", "h2:A/li3"]);
  assert.deepEqual(["box3", "box4"].map((id) => p.$(id).getAttribute("aria-checked")), ["false", "true"]);
});

test("the field of a table row goes after the table, not into it", () => {
  const p = load();
  for (const [id, at] of [["tr2", "h2:A/tr2"], ["th", "h2:A/tr1"]]) {
    p.click(p.$(id));
    assert.equal(p.$("wrap").nextSibling, p.field);
    assert.deepEqual(p.opened.pop(), [at, undefined]);
  }
  assert.equal(p.$("table").nextSibling, null);
});

test("a selection: whitespace runs are one space, and the start block counts", () => {
  const p = load();
  p.select("  switch \n\t DNS  and more  ", p.$("p1").childNodes[0]);
  p.click(p.$("p2"));
  p.select("Second", p.$("p2"));
  p.click(p.$("p1"));
  assert.deepEqual(p.opened, [["h2:A/p1", "switch DNS and more"], ["h2:A/p2", "Second"]]);
});

test("a click clears an old selection before the timer runs", () => {
  const p = load();
  p.select("old selection", p.$("p1").childNodes[0]);
  p.mouseup(p.$("p2"));
  p.clearSelection();
  p.run0();
  assert.deepEqual(p.opened, [["h2:A/p2", undefined]]);
});

test("a click on a link, in a field or in a discussion opens nothing, and so does a selection there", () => {
  const p = load();
  p.click(p.$("p1"));
  p.opened.length = 0;
  for (const id of ["link", "input", "discussion", "discussion-q", "doc"]) { p.click(p.$(id)); }
  for (const id of ["discussion-q", "input"]) {
    p.select("old", p.$(id));
    p.click(p.$("p1"));
  }
  assert.deepEqual(p.opened, []);
});

test("the button of a section opens its first block, not an old selection", () => {
  const p = load({ diagram: true });
  p.select("old selection", p.$("p1").childNodes[0]);
  p.click(p.$("mk"));
  assert.deepEqual(p.opened, [], "the mouseup of the button starts nothing");
  p.$("sec2").insertBefore(p.$("discussion"), p.$("p3"));
  for (const id of ["mk", "mk2", "mk3", "mk4"]) { p.dispatch(p.$(id), "click"); }
  // The third section has no block.
  assert.deepEqual(p.opened.map(([at]) => at), ["h2:A", "p1", FLOW]);
  const icon = { closest: (sel) => p.$("mk").closest(sel), tagName: "svg" };
  p.dispatch(p.$("mk"), "click", { target: icon });
  assert.equal(p.opened.pop()[0], "h2:A", "the icon of the button counts as the button");
});

// ---- diagrams ----

const FLOW = "h2:Flow/diagram1";
const dots = (p) => p.$("svg").children.filter((c) => c.classList.contains("dot"));
const dot = (d) => ({ cx: Number(d.getAttribute("cx")), cy: Number(d.getAttribute("cy")), r: d.getAttribute("r"), fill: d.getAttribute("fill") });
const has = (p, id, cls) => p.$(id).classList.contains(cls);

test("diagram: each part of a node or an edge opens it, with the field below the diagram", () => {
  const p = load({ diagram: true });
  const parts = {
    "/node:A": ["a-shape", "a-text"],
    "/node:B": ["b-shape", "b-text"],
    "/edge:A->B": ["edge-hit", "edge-path", "label-bg", "label-text"],
    "": ["bg", "svg", "lang"],
  };
  for (const [at, ids] of Object.entries(parts)) {
    for (const id of ids) {
      p.click(p.$(id));
      assert.deepEqual(p.opened.pop(), [FLOW + at, undefined], id);
      assert.equal(p.$("dg").nextSibling, p.field);
    }
  }
  p.select("Plan", p.$("a-text").childNodes[0]);
  p.click(p.$("a-text"));
  assert.deepEqual(p.opened.pop(), [FLOW + "/node:A", undefined], "a selection in a diagram counts as a click");
  p.clearSelection();
  p.click(p.$("dg-discussion-q"));
  assert.deepEqual(p.opened, []);
});

test("diagram: the nodes of a gantt chart and a timeline open with their addresses", () => {
  const p = load({ diagram: true });
  for (const node of ["/node:plan", "/node:1:Week 1"]) {
    p.$("a").setAttribute("data-at", FLOW + node);
    p.click(p.$("a-text"));
    assert.equal(p.opened.pop()[0], FLOW + node);
    p.blocks.mark(p.$("a"), true);
    assert.equal(dots(p).length, 1);
  }
});

test("diagram: a mark gives 1 dot, and a click on the dot opens its node", () => {
  const p = load({ diagram: true });
  const mark = (id, on) => p.blocks.mark(p.$(id), on);
  mark("a", true);
  mark("a", true);
  mark("edge", true);
  const [node, edge] = dots(p);
  assert.deepEqual(dot(node), { cx: 90, cy: 10, r: "4", fill: "var(--acc)" }, "top right corner of the box");
  assert.deepEqual(dot(edge), { cx: 50, cy: 80, r: "4", fill: "var(--acc)" }, "middle of the path");
  assert.equal(node.namespaceURI, SVG);
  assert.ok(has(p, "a", "noted") && has(p, "edge", "noted"), "the section gets its colored line");
  p.click(node);
  assert.deepEqual(p.opened.pop(), [FLOW + "/node:A", undefined]);
  p.dispatch(node, "mouseover");
  assert.ok(has(p, "a", "hov"), "the pointer on the dot is on the node");
  mark("a", false);
  assert.deepEqual(dots(p), [edge]);
  assert.ok(!has(p, "a", "noted"));
  mark("dg", true);
  assert.ok(has(p, "dg", "noted"));
  assert.equal(dots(p).length, 1, "a whole diagram has no dot");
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

test("ask: a rejected answer can go again, and 3 rejected timeouts close the page", async () => {
  const p = load({ ask: true, timeout: 1, mode: "reject" });
  const settle = () => new Promise((resolve) => setImmediate(resolve));
  p.type("yes", "note");
  p.clickButton("send");
  await settle();
  assert.match(p.text("err"), /refused/);
  for (let i = 0; i < 4; i += 1) { p.advance(1000); await settle(); }
  assert.deepEqual(p.submits().filter((v) => v.failed), [{ failed: true }]);
  assert.equal(p.closes(), 1);
});

test("the page fits the panel (watchSize runs)", () => {
  const p = load({ ask: true });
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
  test(`theme ${name}: an item click sets data-theme and opens no block`, () => {
    const other = value === "dark" ? "light" : "dark";
    const storage = { [KEY]: other };
    const p = load({ storage });
    assert.equal(theme(p), other, "the stored choice applies at start");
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
    assert.deepEqual(p.opened, []);
    p.clickButton("gear");
    assert.deepEqual(checked(m), MODES.map(([n]) => String(n === name)), "aria-checked follows the choice");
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
      p.click(p.$("p1"));
      assert.equal(p.opened.length, 1, "the page still works");
    });
  }

  test(`theme ${name}: Escape closes the menu first, then the page`, () => {
    const p = load({ ask: true, storage: { [KEY]: value || "" } });
    const m = menuOf(p);
    p.clickButton("gear");
    const ev = p.key("Escape", { target: p.focused() });
    assert.ok(ev.defaultPrevented);
    assert.equal(m.list.hidden, true, "the menu takes the first Escape");
    assert.equal(p.focused(), m.gear);
    assert.equal(p.closes(), 0);
    p.key("Escape");
    assert.equal(p.closes(), 1);
    assert.equal(theme(p), value, "Escape keeps the theme");
  });
}

test("diagram: each theme keeps the addresses, the dots and the hover", () => {
  const p = load({ diagram: true });
  for (const id of ["a", "edge"]) { p.blocks.mark(p.$(id), true); }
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

test("a second click on the gear closes the menu", () => {
  const p = load();
  const m = menuOf(p);
  p.clickButton("gear");
  assert.equal(m.list.hidden, false);
  p.clickButton("gear");
  assert.equal(m.list.hidden, true);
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

test("the menu moves the focus without a scroll", () => {
  const p = load();
  const m = menuOf(p);
  p.clickButton("gear");
  p.key("ArrowDown", { target: m.items[0] });
  p.key("Escape", { target: p.focused() });
  p.clickButton("gear");
  p.clickButton("item-Dark");
  assert.equal(p.focused(), m.gear);
  assert.equal(p.doc.scrolled, 0);
});

test("an unknown stored value is System", () => {
  const p = load({ storage: { [KEY]: "blue" } });
  assert.equal(theme(p), null);
});

(async () => {
  let failed = 0;
  const selected = cases.filter(([name]) => !process.argv[3] || new RegExp(process.argv[3]).test(name));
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
