// Scenario for the live tests of the live review. The harness replaces the two placeholders and puts
// prelude.js in front of it. The proxy of the test (proxy.rs) adds the result to the page.
// It runs inside the real page, in the web view of a real agterm session. It clicks, types and
// presses keys by script: it does not prove the behaviour of a real mouse or a real keyboard.
// A report goes out as the text of a message. A failed step becomes `scenario error: ...`.
(function () {
  "use strict";
  const MODE = "__MODE__";
  const { sleep, themeRun } = npLive;
  const $ = (id) => document.getElementById(id);
  const FLOW = "h2:Flow/diagram1";

  async function until(what, test) {
    const end = Date.now() + 15000;
    for (;;) {
      const v = test();
      if (v) { return v; }
      if (Date.now() >= end) { throw new Error("timeout: " + what); }
      await sleep(50);
    }
  }
  function expect(ok, what) { if (!ok) { throw new Error(what); } }
  const block = (at) => {
    const b = [...document.querySelectorAll("[data-at]")].find((x) => x.getAttribute("data-at") === at);
    expect(b, "no block " + at);
    return b;
  };
  const key = (x, name, more) => x.dispatchEvent(new KeyboardEvent("keydown", Object.assign({ key: name, bubbles: true, cancelable: true }, more)));
  const up = (x) => x.dispatchEvent(new MouseEvent("mouseup", { bubbles: true, cancelable: true }));
  const field = () => document.activeElement;
  async function click(x) {
    window.getSelection().removeAllRanges();
    const before = field();
    up(x);
    await until("a field opens", () => field() !== before && field().tagName === "TEXTAREA");
    return field();
  }
  function type(x, text) {
    x.value = text;
    x.dispatchEvent(new Event("input", { bubbles: true }));
  }
  function send(x, text) { type(x, text); key(x, "Enter"); }
  const box = (x) => x.closest(".talk");
  const said = (x) => box(x).querySelector(".said");
  const ready = () => until("the plan", () => document.querySelector("#doc [data-at]") && $("agent").className === "waits");
  const paint = (x) => { const c = getComputedStyle(x); return { fill: c.fill, stroke: c.stroke, strokeWidth: c.strokeWidth }; };
  const node = (id) => block(FLOW + "/node:" + id).querySelector(":scope > :not(text)");
  const dot = (b) => { expect(b.dot && b.dot.isConnected, "no dot"); const c = getComputedStyle(b.dot); return { fill: c.fill, r: b.dot.r.baseVal.value }; };

  // tests/live/review.rs edits the plan while the page is open.
  async function talk() {
    const rep = { host: !!window.agterm };
    const [closed, open] = document.querySelectorAll("#doc details");
    closed.querySelector("summary").click();
    const draft = open.querySelector("textarea");
    const p = block("h2:Storage/p2");
    window.scrollTo(0, 150);
    const input = await click(p);
    rep.below = p.nextElementSibling === box(input);
    type(input, "How long?");
    key(input, "Enter", { shiftKey: true });
    expect(said(input).children.length === 0, "Shift+Enter sent the message");
    key(input, "Enter");
    rep.atOnce = said(input).textContent;
    rep.emptied = input.value === "" && field() === input;
    draft.focus({ preventScroll: true });
    type(draft, "not sent yet");
    draft.setSelectionRange(3, 6);
    // The web view drops the selection when the page of another test takes the focus of the window.
    // The page of another test can take the focus of the window, and the web view then drops the
    // selection. So set it again, and read it directly after the update.
    document.addEventListener("selectionchange", () => {
      if (field() === draft && draft.selectionEnd !== 6) { draft.setSelectionRange(3, 6); }
    });
    new MutationObserver(() => {
      if (p.nextElementSibling.tagName === "DETAILS") { rep.selection = rep.selection || [draft.selectionStart, draft.selectionEnd]; }
    }).observe($("doc"), { childList: true, subtree: true });
    const seen = (b) => { const r = b.getBoundingClientRect(); return r.bottom > 45 && r.top < window.innerHeight; };
    const fixed = seen(draft) ? draft : [...document.querySelectorAll("#doc [data-at]")].find(seen);
    const top = fixed.getBoundingClientRect().top;
    rep.scrolled = window.scrollY > 0;
    const now = await until("the answer in the plan", () => p.nextElementSibling.tagName === "DETAILS" && p.nextElementSibling);
    rep.answer = now.textContent.includes("3 days");
    rep.at = p.getAttribute("data-at");
    rep.sameField = draft.isConnected && field() === draft && draft.value === "not sent yet";
    rep.expanded = closed.isConnected && closed.open;
    // A visible field with the focus keeps its place on the screen, else the first visible block.
    rep.moved = Math.round(fixed.getBoundingClientRect().top - top);
    rep.ownBoxes = document.querySelectorAll("#doc .talk").length;
    rep.disabled = $("approve").getAttribute("aria-disabled");
    $("approve").click();
    rep.draftStopsApproval = !$("say").hidden && $("say").textContent;
    send(draft, JSON.stringify(rep));
    await until("the approval is possible", () => $("approve").getAttribute("aria-disabled") === "false");
    key(document.body, "Enter", { metaKey: true });
  }

  // 1 message for each kind of block.
  async function places() {
    const x = (at) => block(at);
    async function say(target, place, text) {
      const input = await click(target);
      expect(place(box(input)), "wrong place of the field for " + text);
      const r = input.getBoundingClientRect();
      expect(r.width > 200 && r.height > 20, "the field for " + text + " is " + r.width + "x" + r.height);
      send(input, text);
      expect(said(input).textContent.includes(text), "the message is not in its place: " + text);
    }
    const li = x("h2:Rollout/li1");
    await say(li, (b) => b.parentNode === li, "item");
    const tr = x("h2:Rollout/tr2");
    await say(tr, (b) => b.previousElementSibling === tr.closest(".table-wrap"), "row");
    document.querySelector('section[data-name="Rollout"] .block-marker').click();
    const head = field();
    expect(x("h2:Rollout").nextElementSibling === box(head), "wrong place for the heading");
    send(head, "heading");
    const code = x("code1");
    const lines = code.querySelectorAll(".code-line");
    const range = document.createRange();
    range.setStart(lines[0].firstChild, 0);
    range.setEnd(lines[1].firstChild, lines[1].firstChild.data.length);
    window.getSelection().addRange(range);
    up(lines[0]);
    await until("the field of the selection", () => code.nextElementSibling === box(field() || code));
    send(field(), "selection");
    const line = getComputedStyle(x("h2:Rollout").closest("section"), "::before").content;
    expect(line !== "none" && line !== "normal", "no line at the section");
  }

  async function diagram() {
    const rep = { dark: matchMedia("(prefers-color-scheme: dark)").matches, plain: paint(node("Draft")) };
    node("Draft").dispatchEvent(new MouseEvent("mouseover", { bubbles: true }));
    rep.hover = paint(node("Draft"));
    document.body.dispatchEvent(new MouseEvent("mouseover", { bubbles: true }));
    const review = block(FLOW + "/node:Review");
    const r = review.querySelector("rect").getBoundingClientRect();
    const hit = document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2);
    expect(hit && hit.closest("[data-at]") === review, "the real hit test does not find the node");
    const input = await click(hit);
    const dg = document.querySelector(".diagram-block");
    rep.below = dg.nextElementSibling === box(input);
    rep.about = box(input).querySelector(".about").textContent;
    rep.open = paint(node("Review"));
    send(input, "node");
    rep.nodeDot = dot(review);
    const edge = block(FLOW + "/edge:Review->Fix");
    send(await click(edge), "edge");
    rep.edgeDot = dot(edge);
    input.focus();
    const again = await click(edge.dot);
    rep.dotOpensEdge = said(again).textContent.includes("edge");
    send(await click(dg), "whole");
    send(await click(block("h2:Flow/p1")), JSON.stringify(rep));
  }

  async function schedule() {
    for (const id of ["1/node:1:Week 1", "2/node:gantt_1"]) {
      const b = block("h2:Schedule/diagram" + id);
      send(await click(b), id);
      dot(b);
    }
  }

  async function escape() {
    const li = block("h2:Rollout/li1");
    const first = await click(li);
    key(first, "Escape");
    expect(!first.isConnected && $("say").hidden, "Escape did not close the field");
    const input = await click(li);
    type(input, "draft");
    input.blur();
    key(document.body, "Escape");
    expect(/Press Escape again/.test($("say").textContent), "no question: " + $("say").textContent);
    await sleep(2000);
    expect(input.isConnected && input.value === "draft", "the first Escape lost the text");
    key(document.body, "Escape");
  }

  async function theme(last) {
    send(await click(block(FLOW + "/node:Draft")), "queued");
    const input = await click(block("h2:Flow/p1"));
    type(input, "draft");
    window.scrollTo(0, 40);
    const y = window.scrollY;
    await sleep(500);
    // The colors of the button when the approval is possible.
    $("approve").setAttribute("aria-disabled", "false");
    const rep = await themeRun({
      node: () => node("Fix"),
      cylinder: () => node("Store"),
      author: () => node("Owner"),
      edgeLabel: () => document.querySelector('#doc svg text[fill="var(--dg-lt)"]'),
      dot: () => document.querySelector(".dot"),
    }, last);
    rep.kept = { draft: input.value, connected: input.isConnected, dots: document.querySelectorAll(".dot").length, scrollY: window.scrollY === y };
    send(input, JSON.stringify(rep));
  }

  const [name, value] = MODE.split(":");
  const modes = { talk, places, diagram, schedule, escape, theme };
  ready().then(() => modes[name](value)).catch(async (e) => {
    send(await click(document.querySelector("[data-at]")), "scenario error: " + e);
  });
})();
