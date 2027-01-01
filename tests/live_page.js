// Runs bridge.js, blocks.js and live.js in a small fake page with a fake server.
// Usage: node live_page.js <assets folder>. Exit code 0 when all cases pass.
// The live tests check the same page in a real web view, with the layout and the scroll position.
"use strict";
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const vm = require("node:vm");

const scripts = ["bridge.js", "blocks.js", "live.js"]
  .map((f) => fs.readFileSync(path.join(process.argv[2], f), "utf8"));
const settle = async () => { for (let i = 0; i < 20; i += 1) { await new Promise((r) => setImmediate(r)); } };

// ---- the fake tree ----

class Node {
  constructor(type) { this.nodeType = type; this.parentNode = null; this.childNodes = []; }
  get isConnected() { let n = this; while (n.parentNode) { n = n.parentNode; } return n.root === true; }
  get parentElement() { return this.parentNode; }
  get nextSibling() { const s = this.parentNode ? this.parentNode.childNodes : []; return s[s.indexOf(this) + 1] || null; }
  get nextElementSibling() { let n = this.nextSibling; while (n && n.nodeType !== 1) { n = n.nextSibling; } return n; }
  remove() {
    if (!this.parentNode) { return; }
    const s = this.parentNode.childNodes;
    s.splice(s.indexOf(this), 1);
    this.parentNode = null;
  }
}
class Text extends Node {
  constructor(data) { super(3); this.data = data; }
  get textContent() { return this.data; }
  get outerHTML() { return this.data; }
}
function matches(x, simple) {
  const m = simple.trim().match(/^(\w+|\*)?(#[\w-]+)?(\.[\w-]+)?(?:\[([\w-]+)(?:="([^"]*)")?\])?$/);
  assert.ok(m, "the fake does not know the selector " + simple);
  const [, tag, id, cls, attr, value] = m;
  return (!tag || tag === "*" || x.tagName.toLowerCase() === tag) && (!id || x.id === id.slice(1))
    && (!cls || x.classList.contains(cls.slice(1)))
    && (!attr || (x.hasAttribute(attr) && (value === undefined || x.getAttribute(attr) === value)));
}
class Element extends Node {
  constructor(tag, doc) {
    super(1);
    Object.assign(this, { tagName: tag.toUpperCase(), doc, attrs: new Map(), listeners: {}, style: {}, value: "", hidden: false, checked: false, scrollHeight: 20 });
    const has = () => new Set((this.getAttribute("class") || "").split(" ").filter(Boolean));
    const set = (s) => { if (s.size) { this.setAttribute("class", [...s].join(" ")); } else { this.removeAttribute("class"); } };
    this.classList = {
      contains: (c) => has().has(c),
      add: (c) => set(has().add(c)),
      remove: (c) => { const s = has(); s.delete(c); set(s); },
      toggle: (c, on) => this.classList[on ? "add" : "remove"](c),
    };
  }
  get id() { return this.getAttribute("id") || ""; }
  get className() { return this.getAttribute("class") || ""; }
  set className(v) { if (v) { this.setAttribute("class", v); } else { this.removeAttribute("class"); } }
  get open() { return this.hasAttribute("open"); }
  set open(v) { if (v) { this.setAttribute("open", ""); } else { this.removeAttribute("open"); } }
  get attributes() { return [...this.attrs].map(([name, value]) => ({ name, value })); }
  getAttribute(n) { return this.attrs.has(n) ? this.attrs.get(n) : null; }
  setAttribute(n, v) { this.attrs.set(n, String(v)); }
  hasAttribute(n) { return this.attrs.has(n); }
  removeAttribute(n) { this.attrs.delete(n); }
  get children() { return this.childNodes.filter((n) => n.nodeType === 1); }
  get content() { return this; }
  get ownerSVGElement() { return null; }
  get textContent() { return this.childNodes.map((n) => n.textContent).join(""); }
  set textContent(s) { [...this.childNodes].forEach((n) => n.remove()); if (s) { this.appendChild(new Text(s)); } }
  get outerHTML() {
    const attrs = this.attributes.map((a) => " " + a.name + '="' + a.value + '"').join("");
    return "<" + this.tagName + attrs + ">" + this.childNodes.map((n) => n.outerHTML).join("") + "</>";
  }
  set innerHTML(html) {
    this.textContent = "";
    let at = this;
    for (const [, close, tag, attrs, text] of html.matchAll(/<(\/)?([\w]+)([^>]*)>|([^<]+)/g)) {
      if (text !== undefined) { at.appendChild(new Text(text)); } else if (close) { at = at.parentNode; } else {
        const x = at.appendChild(new Element(tag, this.doc));
        for (const [, n, v] of attrs.matchAll(/([\w-]+)(?:="([^"]*)")?/g)) { x.setAttribute(n, v || ""); }
        if (tag !== "input") { at = x; }
      }
    }
  }
  insertBefore(n, ref) {
    n.remove();
    const s = this.childNodes;
    s.splice(ref ? s.indexOf(ref) : s.length, 0, n);
    n.parentNode = this;
    return n;
  }
  appendChild(n) { return this.insertBefore(n, null); }
  append(...list) { list.forEach((n) => this.appendChild(n)); }
  contains(n) { for (; n; n = n.parentNode) { if (n === this) { return true; } } return false; }
  closest(sel) {
    for (let n = this; n && n.nodeType === 1; n = n.parentNode) { if (sel.split(",").some((s) => matches(n, s))) { return n; } }
    return null;
  }
  querySelectorAll(sel) {
    const out = [];
    const walk = (x) => x.children.forEach((c) => { if (sel.split(",").some((s) => matches(c, s))) { out.push(c); } walk(c); });
    walk(this);
    return out;
  }
  querySelector(sel) { return sel.includes(":scope") ? null : this.querySelectorAll(sel)[0] || null; }
  addEventListener(type, fn) { (this.listeners[type] = this.listeners[type] || []).push(fn); }
  focus() { this.doc.active = this; }
  blur() { this.doc.active = null; }
  setSelectionRange(a, b) { this.selectionStart = a; this.selectionEnd = b; }
  getBoundingClientRect() { return { top: 100, bottom: 120, height: 20 }; }
  scrollIntoView() {}
}

// ---- the page ----

const IDS = { preview: "input", "preview-label": "label", agent: "span", approve: "button", theme: "span", say: "div", doc: "div", clean: "div" };
const p = (n, text) => `<p data-at="p${n}" data-q="${text}" tabindex="0">${text}</p>`;
// The messages are separated with "|".
const talkOf = (n, text, open) => `<details${open ? ' open=""' : ""} data-at="d${n}" data-q="${text.replaceAll("|", " ")}"><summary>s</summary><div>${text.replaceAll("|", "</div><div>")}</div></details>`;
const section = (html) => `<section class="block">${html}</section>`;

async function load(html) {
  const doc = { listeners: {}, readyState: "complete", active: null };
  const body = new Element("body", doc);
  body.root = true;
  const ids = {};
  for (const [id, tag] of Object.entries(IDS)) {
    ids[id] = body.appendChild(new Element(tag, doc));
    ids[id].setAttribute("id", id);
  }
  Object.assign(doc, {
    body,
    documentElement: new Element("html", doc),
    getElementById: (id) => body.querySelectorAll("#" + id)[0] || null,
    querySelector: (s) => body.querySelector(s),
    createElement: (tag) => new Element(tag, doc),
    addEventListener: (type, fn) => { (doc.listeners[type] = doc.listeners[type] || []).push(fn); },
  });
  Object.defineProperty(doc, "activeElement", { get: () => (doc.active && doc.active.isConnected ? doc.active : body) });
  const server = { rev: 1, version: 1, html, clean: undefined, messages: [], agent: "waits", ready: true, down: false, posts: [], waiting: null };
  const timers = [];
  const json = (v) => ({ ok: true, json: async () => v, text: async () => String(v) });
  const view = (version) => {
    const { rev, messages, agent, ready, end } = server;
    const v = { rev, version: server.version, messages: JSON.parse(JSON.stringify(messages)), agent, ready, end };
    if (version !== server.version) { v.html = server.html; v.clean = server.clean; }
    return json(v);
  };
  async function fetch(url, o) {
    if (server.down) { throw new Error("down"); }
    if (url.startsWith("state/")) {
      if (server.gone === "all") { return { ok: false, status: 410 }; }
      const [, rev, version] = url.split("/").map(Number);
      if (rev === server.rev) { await new Promise((r) => { server.waiting = r; }); }
      return view(version);
    }
    server.posts.push([url, o.body]);
    if (server.gone) { return { ok: false, status: 410, text: async () => "The review is over." }; }
    if (url === "note") {
      if (JSON.parse(o.body).version !== server.version) { return { ok: false, status: 409 }; }
      server.messages.push(Object.assign(JSON.parse(o.body), { stage: "sent" }));
      server.rev += 1;
      const rev = server.rev;
      setImmediate(() => server.waiting && server.waiting());
      return json(rev);
    }
    if (url === "approve" && !server.ready) { return { ok: false, text: async () => "1 discussion is open." }; }
    return json(true);
  }
  const win = { addEventListener() {}, innerHeight: 800, scrollBy() {}, location: { protocol: "http:" } };
  const ctx = { window: win, document: doc, fetch, setTimeout: (f) => timers.push(f), Uint32Array, Promise, JSON };
  vm.createContext(ctx);
  scripts.forEach((s) => vm.runInContext(s, ctx));
  await settle();
  const page = {
    ids, server, doc,
    at: (at) => ids.doc.querySelectorAll("[data-at]").find((x) => x.getAttribute("data-at") === at),
    field: () => (doc.activeElement.tagName === "TEXTAREA" ? doc.activeElement : null),
    fire(x, type, more) {
      const e = Object.assign({ target: x, prevented: false, preventDefault() { this.prevented = true; } }, more);
      for (let n = x; n; n = n.parentNode) { (n.listeners[type] || []).forEach((f) => f(e)); }
      (doc.listeners[type] || []).forEach((f) => f(e));
      return e;
    },
    key: (x, key, more) => page.fire(x, "keydown", Object.assign({ key }, more)),
    async tick() { timers.splice(0).forEach((f) => f()); await settle(); },
    async click(x) { page.fire(x, "mouseup"); await page.tick(); return page.field(); },
    type(x, text) { x.value = text; page.fire(x, "input"); },
    async change(next) {
      Object.assign(server, next);
      server.rev += 1;
      if (next.html !== undefined) { server.version += 1; }
      server.waiting();
      await settle();
    },
  };
  return page;
}

const tests = [];
const test = (name, fn) => tests.push([name, fn]);

test("a message shows at once, goes to the server and gives way to the discussion in the plan", async () => {
  const page = await load(section(p(1, "one") + p(2, "two")));
  const input = await page.click(page.at("p1"));
  const box = input.closest(".talk");
  assert.equal(page.at("p1").nextSibling, box);
  page.type(input, " why? ");
  assert.equal(page.key(input, "Enter", { shiftKey: true }).prevented, false);
  page.key(input, "Enter", { isComposing: true });
  page.key(input, "Enter", { keyCode: 229 });
  assert.equal(page.server.posts.length, 0, "an input method uses Enter for its own text");
  page.key(input, "Enter");
  assert.match(box.textContent, /why\?Sending/);
  assert.equal(input.value, "");
  await settle();
  const sent = JSON.parse(page.server.posts[0][1]);
  assert.deepEqual([sent.at, sent.quote, sent.note], ["p1", "one", "why?"]);
  assert.match(box.textContent, /why\?Sent/);
  assert.ok(page.at("p1").classList.contains("noted"));
  await page.change({ messages: [], html: section(p(1, "one") + talkOf(1, "why? because", true) + p(2, "two")) });
  assert.equal(box.isConnected, false);
  assert.equal(page.field().closest("details"), page.at("d1"), "the user goes on in the discussion");
  assert.equal(page.at("p1").classList.contains("noted"), false);
});

test("an update keeps the field, its text and its block when blocks above it change", async () => {
  const page = await load(section(p(1, "one") + p(2, "two") + talkOf(1, "a", false)));
  const block = page.at("p2");
  const input = await page.click(block);
  page.type(input, "draft");
  input.setSelectionRange(1, 3);
  page.at("d1").open = true;
  await page.change({ html: section(p(1, "new") + p(2, "one") + p(3, "two") + talkOf(1, "a|b", false)) });
  assert.equal(page.at("p3"), block);
  assert.equal(block.nextSibling, input.closest(".talk"));
  assert.equal(page.field(), input);
  assert.deepEqual([input.value, input.selectionStart], ["draft", 1]);
  assert.equal(page.at("d1").open, true, "an update does not close a discussion");
  assert.match(page.at("d1").textContent, /ab/);
  page.key(input, "Enter");
  await settle();
  assert.equal(JSON.parse(page.server.posts[0][1]).at, "p3");
});

test("a started text survives the removal of its discussion and of all blocks", async () => {
  const page = await load(section(p(1, "one") + talkOf(1, "a", true)));
  const input = page.at("d1").querySelector("textarea");
  page.type(input, "draft");
  await page.change({ html: section(p(1, "one")) });
  assert.ok(input.isConnected);
  await page.change({ html: "" });
  assert.ok(input.isConnected);
  await page.change({ html: section(p(1, "other")) });
  assert.ok(input.isConnected);
  assert.equal(input.value, "draft");
});

test("each discussion has 1 field at its end, also after an update", async () => {
  const page = await load(section(talkOf(1, "a", true)));
  await page.change({ html: section(talkOf(1, "a", true).replace("</details>", "<div>b</div></details>")) });
  const d = page.at("d1");
  assert.equal(d.querySelectorAll("textarea").length, 1);
  assert.ok(d.childNodes[d.childNodes.length - 1].classList.contains("talk"));
});

test("without a connection the message stays on the page and is sent later", async () => {
  const page = await load(section(p(1, "one")));
  const input = await page.click(page.at("p1"));
  page.server.down = true;
  page.type(input, "why");
  page.key(input, "Enter");
  await settle();
  assert.match(page.ids.say.textContent, /No connection/);
  assert.match(input.closest(".talk").textContent, /whySending/);
  page.server.down = false;
  await page.tick();
  assert.equal(page.server.posts.length, 1);
  await page.change({});
  assert.equal(page.ids.say.hidden, true);
});

test("only an empty field of another block closes", async () => {
  const page = await load(section(p(1, "one") + p(2, "two") + p(3, "three")));
  const first = await page.click(page.at("p1"));
  const second = await page.click(page.at("p2"));
  assert.equal(first.isConnected, false);
  page.type(second, "draft");
  await page.click(page.at("p3"));
  assert.equal(second.isConnected, true);
});

test("a started reply stays in its discussion when a new one comes before it", async () => {
  const page = await load(section(p(1, "one") + talkOf(1, "You why not", true)));
  const input = page.at("d1").querySelector("textarea");
  input.focus();
  page.type(input, "draft");
  await page.change({ html: section(p(1, "one") + talkOf(1, "You why not now", true) + talkOf(2, "You why not|Agent because of the cost", true)) });
  assert.equal(input.closest("details"), page.at("d2"));
  assert.equal(page.field(), input);
  page.key(input, "Enter");
  await settle();
  assert.equal(JSON.parse(page.server.posts[0][1]).at, "d2");
});

test("a field stays at its changed paragraph when a new paragraph comes before it", async () => {
  const page = await load(section(p(1, "keep logs for three days")));
  const block = page.at("p1");
  const input = await page.click(block);
  page.type(input, "draft");
  await page.change({ html: section(p(1, "a new text") + p(2, "keep logs for four days")) });
  assert.equal(page.at("p2"), block);
  assert.equal(block.nextSibling, input.closest(".talk"));
});

test("a started text of a removed block goes with its quote to the block that shows it", async () => {
  const page = await load(section(p(1, "one")) + "<hr></hr>" + `<div>${p(2, "two")}</div>`);
  const input = await page.click(page.at("p2"));
  page.type(input, "draft");
  await page.change({ html: section(p(1, "one")) });
  assert.equal(page.at("p1").nextSibling, input.closest(".talk"));
  assert.match(input.closest(".talk").textContent, /two/);
  page.key(input, "Enter");
  await settle();
  const sent = JSON.parse(page.server.posts[0][1]);
  assert.deepEqual([sent.at, sent.quote], ["p1", "two"]);
});

test("a started reply stays when another discussion begins with the same message", async () => {
  const page = await load(section(p(1, "one") + talkOf(1, "You why|Agent a", true)));
  const input = page.at("d1").querySelector("textarea");
  page.type(input, "draft");
  await page.change({ html: section(p(1, "one") + talkOf(1, "You why|Agent b", true) + talkOf(2, "You why|Agent a|You c", true)) });
  assert.equal(input.closest("details"), page.at("d2"));
});

test("a started reply does not move into another discussion that replaces its own", async () => {
  const page = await load(section(p(1, "one") + talkOf(1, "You why not", true)));
  const input = page.at("d1").querySelector("textarea");
  input.focus();
  page.type(input, "draft");
  await page.change({ html: section(p(1, "one") + talkOf(1, "You why not now", true)) });
  assert.match(input.closest(".talk").textContent, /why not/);
  assert.equal(page.field(), input);
  page.key(input, "Enter");
  await settle();
  assert.equal(JSON.parse(page.server.posts[0][1]).quote, "You why not");
});

test("a field and a waiting message follow their block into another section", async () => {
  const page = await load(section(p(1, "one") + p(2, "two words")) + "<hr></hr>" + section(p(3, "end")));
  const input = await page.click(page.at("p2"));
  page.type(input, "sent");
  page.server.version += 1;
  page.server.html = section(p(1, "one")) + "<hr></hr>" + section(p(2, "end") + p(3, "two words"));
  page.key(input, "Enter");
  page.type(input, "draft");
  await settle();
  page.server.rev += 1;
  page.server.waiting();
  await settle();
  await page.tick();
  assert.equal(page.server.messages[0].at, "p3");
  assert.equal(page.at("p3").nextSibling, input.closest(".talk"));
  assert.equal(page.field(), input);
});

test("a message for an older version goes again with the new address", async () => {
  const page = await load(section(p(1, "one")));
  const input = await page.click(page.at("p1"));
  page.type(input, "why");
  page.server.version += 1;
  page.server.html = section(p(1, "new") + p(2, "one"));
  page.key(input, "Enter");
  await settle();
  assert.equal(page.server.messages.length, 0);
  page.server.rev += 1;
  page.server.waiting();
  await settle();
  await page.tick();
  assert.deepEqual([page.server.messages.length, page.server.messages[0].at], [1, "p2"]);
});

test("a message that is too long stays in its field", async () => {
  const page = await load(section(p(1, "one")));
  const input = await page.click(page.at("p1"));
  page.type(input, "x".repeat(4e5));
  page.key(input, "Enter");
  await settle();
  assert.equal(page.server.posts.length, 0);
  assert.equal(input.value.length, 4e5);
  assert.match(page.ids.say.textContent, /too long/);
});

test("a started text stops the approval, and so does the server", async () => {
  const page = await load(section(p(1, "one")));
  const input = await page.click(page.at("p1"));
  page.type(input, "draft");
  input.blur();
  page.key(page.doc.body, "Enter", { metaKey: true });
  await settle();
  assert.equal(page.field(), input);
  assert.match(page.ids.say.textContent, /not sent/);
  assert.equal(page.server.posts.length, 0);
  page.type(input, "");
  page.server.ready = false;
  page.fire(page.ids.approve, "click");
  await settle();
  assert.equal(page.ids.say.textContent, "1 discussion is open.");
  page.server.ready = true;
  page.fire(page.ids.approve, "click");
  await settle();
  assert.deepEqual(page.server.posts[1], ["approve", "1"]);
  assert.match(page.ids.say.textContent, /Approved/);
  assert.equal(page.doc.body.inert, true);
});

test("Enter on a focused block opens its field", async () => {
  const page = await load(section(p(1, "one") + p(2, "two")));
  assert.equal(page.key(page.at("p2"), "Enter").prevented, true);
  assert.equal(page.at("p2").nextSibling, page.field().closest(".talk"));
});

test("the page stops when another page or the server ends the review", async () => {
  for (const [end, text] of [["approved", /^Approved/], ["dismissed", /^The review is over/]]) {
    const page = await load(section(p(1, "one")));
    await page.change({ end });
    assert.match(page.ids.say.textContent, text);
    assert.equal(page.doc.body.inert, true);
    page.server.down = true;
    await page.tick();
    assert.match(page.ids.say.textContent, text, "the page asks for nothing more");
  }
});

test("a message that the server refuses after the end stays visible and is not sent again", async () => {
  const page = await load(section(p(1, "one")));
  const input = await page.click(page.at("p1"));
  page.server.gone = true;
  for (const text of ["first", "second"]) {
    page.type(input, text);
    page.key(input, "Enter");
  }
  await settle();
  assert.match(page.ids.say.textContent, /^The review is over. Your last message is not sent/);
  assert.match(input.closest(".talk").textContent, /firstNot sent.*secondNot sent/);
  await page.tick();
  assert.equal(page.server.posts.length, 1);
  assert.equal(page.doc.body.inert, true);
});

test("the page stops when the server refuses it", async () => {
  const page = await load(section(p(1, "one")));
  page.server.gone = "all";
  await page.change({});
  await page.tick();
  assert.match(page.ids.say.textContent, /^The review is over. You can/);
});

test("Escape closes the field, then the page, and asks when something is not sent", async () => {
  const page = await load(section(p(1, "one")));
  const input = await page.click(page.at("p1"));
  page.type(input, "draft");
  input.blur();
  page.key(page.doc.body, "Escape");
  assert.match(page.ids.say.textContent, /Press Escape again/);
  assert.equal(page.server.posts.length, 0);
  input.focus();
  page.key(input, "Escape");
  assert.equal(input.isConnected, false);
  page.key(page.doc.body, "Escape");
  await settle();
  assert.deepEqual(page.server.posts, [["close", undefined]]);
});

test("the page shows the state of the agent and a message that the agent lost", async () => {
  const page = await load(section(p(1, "one")));
  assert.equal(page.ids.agent.textContent, "The agent waits for your messages");
  assert.equal(page.ids.approve.getAttribute("aria-disabled"), "false");
  const lost = { id: "x", at: "p1", quote: "old", note: "why", stage: "missed" };
  await page.change({ agent: "silent", ready: false, messages: [lost], clean: "<p>c</p>", html: section(p(1, "one")) });
  assert.equal(page.ids.agent.textContent, "The agent is silent");
  assert.equal(page.ids.approve.getAttribute("aria-disabled"), "true");
  assert.match(page.ids.doc.textContent, /oldwhyThe agent did not put this message/);
  assert.equal(page.ids["preview-label"].hidden, false);
});

(async () => {
  let failed = 0;
  for (const [name, fn] of tests) {
    try { await fn(); } catch (e) { failed += 1; console.error("FAILED " + name + "\n" + e.stack); }
  }
  process.exit(failed ? 1 : 0);
})();
