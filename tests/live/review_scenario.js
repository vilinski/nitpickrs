// Scenario for the live test of the `review` page. The harness replaces the two placeholders and
// the wrapper of `agtermctl` appends the result to the page file, after `</html>`.
// It runs inside the real page, in the web view of a real agterm session.
// setTimeout is used on purpose: a hidden web view may not draw frames (no requestAnimationFrame)
// and may not fire a ResizeObserver.
// The reports go out as the text of a note, because that text reaches stdout of `nitpickrs review`.
(function () {
  "use strict";
  const SESSION_ID = "__SESSION_ID__";
  // notes, long, deadline, escape, earlier: see run().
  const MODE = "__MODE__";
  const FIT_WAIT_MS = 8000;
  const STEP_WAIT_MS = 4000;
  // The time between the first and the second Escape of the mode "escape". The test checks it.
  const ESCAPE_PAUSE_MS = 4000;

  const $ = function (id) { return document.getElementById(id); };

  function sleep(ms) {
    return new Promise(function (resolve) { setTimeout(resolve, ms); });
  }

  async function until(what, test, ms) {
    const end = Date.now() + (ms || STEP_WAIT_MS);
    for (;;) {
      const v = test();
      if (v) { return v; }
      if (Date.now() >= end) { throw new Error("timeout: " + what); }
      await sleep(50);
    }
  }

  function block(at) {
    const b = document.querySelector('[data-at="' + at + '"]');
    if (!b) { throw new Error("no block " + at); }
    return b;
  }

  // The object with this id, at any depth of the tree reply.
  function findSession(node) {
    if (!node || typeof node !== "object") { return null; }
    if (node.id === SESSION_ID && !Array.isArray(node)) { return node; }
    const keys = Object.keys(node);
    for (let i = 0; i < keys.length; i += 1) {
      const hit = findSession(node[keys[i]]);
      if (hit) { return hit; }
    }
    return null;
  }

  async function ownSession() {
    const s = findSession(await window.agterm.request("tree"));
    if (!s) { throw new Error("session " + SESSION_ID + " not in the tree reply"); }
    return s;
  }

  function zoomOf(s) {
    const o = Array.isArray(s.htmlOverlays) ? s.htmlOverlays[0] : null;
    return o && typeof o.zoom === "number" && o.zoom > 0 ? o.zoom : 1;
  }

  function bodyHeight() {
    return document.body.getBoundingClientRect().height;
  }

  // Wait until the panel height equals body height x zoom, at most FIT_WAIT_MS.
  async function waitForFit() {
    const end = Date.now() + FIT_WAIT_MS;
    let s = await ownSession();
    while (!(typeof s.overlayHeight === "number"
      && Math.abs(s.overlayHeight - bodyHeight() * zoomOf(s)) <= 2) && Date.now() < end) {
      await sleep(100);
      s = await ownSession();
    }
    return s;
  }

  // Wait until the panel height stays the same for 1 s: a capped panel never equals the body.
  async function waitForSettled() {
    const end = Date.now() + FIT_WAIT_MS;
    let s = await ownSession();
    let last = s.overlayHeight;
    let since = Date.now();
    while (Date.now() < end && (typeof last !== "number" || Date.now() - since < 1000)) {
      await sleep(100);
      s = await ownSession();
      if (s.overlayHeight !== last) { last = s.overlayHeight; since = Date.now(); }
    }
    return s;
  }

  function sendRect() {
    const r = $("send").getBoundingClientRect();
    return { top: r.top, bottom: r.bottom };
  }

  function report(s) {
    const send = sendRect();
    const bar = $("bar").getBoundingClientRect();
    return {
      zoom: zoomOf(s),
      bodyHeight: bodyHeight(),
      overlayWidth: s.overlayWidth,
      overlayHeight: s.overlayHeight,
      innerHeight: window.innerHeight,
      scrollHeight: document.documentElement.scrollHeight,
      scrollY: window.scrollY,
      sendTop: send.top,
      sendBottom: send.bottom,
      barTop: bar.top,
      barBottom: bar.bottom,
    };
  }

  // A click on a block ends with `mouseup`, which bubbles to the document.
  async function clickBlock(at) {
    const b = block(at);
    window.getSelection().removeAllRanges();
    b.dispatchEvent(new MouseEvent("mouseup", { bubbles: true, cancelable: true }));
    await until("the card of " + at + " opens", function () { return !$("card").hidden; });
    return b;
  }

  // Select `text` inside the block, then end the selection with `mouseup` on the block.
  async function selectIn(at, text) {
    const b = block(at);
    const walker = document.createTreeWalker(b, NodeFilter.SHOW_TEXT);
    let node = walker.nextNode();
    while (node && node.data.indexOf(text) < 0) { node = walker.nextNode(); }
    if (!node) { throw new Error("no text " + text + " in " + at); }
    const start = node.data.indexOf(text);
    const range = document.createRange();
    range.setStart(node, start);
    range.setEnd(node, start + text.length);
    const sel = window.getSelection();
    sel.removeAllRanges();
    sel.addRange(range);
    if (sel.toString() !== text) { throw new Error("the selection is " + sel.toString()); }
    b.dispatchEvent(new MouseEvent("mouseup", { bubbles: true, cancelable: true }));
    await until("the card of the selection opens", function () {
      return !$("card").hidden && $("card-quote").textContent === text;
    });
  }

  function writeNote(text) {
    const note = $("card-note");
    note.value = text;
    note.dispatchEvent(new Event("input", { bubbles: true }));
  }

  function escape() {
    document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
  }

  function expect(ok, what) {
    if (!ok) { throw new Error(what); }
  }

  async function modeNotes() {
    const s = await waitForFit();
    const first = report(s);
    await clickBlock("h2:Rollout/li1");
    expect($("card-quote").textContent === "Prepare", "the quote of the click is " + $("card-quote").textContent);
    writeNote(JSON.stringify(first));
    $("card-add").click();
    expect($("card").hidden && $("queue").children.length === 1, "Add note did not queue the note");
    await selectIn("h2:Rollout/p1", "switch DNS");
    writeNote("second note");
    $("send").click();
  }

  async function modeLong() {
    let s = await waitForSettled();
    const top = report(s);
    window.scrollTo(0, document.documentElement.scrollHeight);
    const root = document.documentElement;
    await until("the page scrolls to the end", function () {
      return window.scrollY > 0 && window.scrollY + root.clientHeight >= root.scrollHeight - 2;
    });
    await sleep(300);
    s = await ownSession();
    const end = report(s);
    await clickBlock("h2:Rollout");
    writeNote(JSON.stringify({ top: top, end: end }));
    $("send").click();
  }

  async function modeDeadline() {
    await waitForFit();
    await clickBlock("h2:Rollout/li1");
    writeNote("written before the deadline");
    // Nothing more: the page sends the note itself before the deadline.
  }

  async function modeEscape() {
    await waitForFit();
    await clickBlock("h2:Rollout/li1");
    writeNote("dropped");
    escape();
    await sleep(100);
    expect($("card").hidden, "Escape did not close the card");
    expect($("card-note").value === "", "Escape did not drop the text of the card");
    expect($("queue").children.length === 0, "Escape queued the text of the card");
    expect($("confirm").hidden, "Escape with a card showed the confirmation");
    await clickBlock("h2:Rollout/li2");
    writeNote("queued");
    $("card-add").click();
    expect($("queue").children.length === 1, "Add note did not queue the note");
    escape();
    await sleep(100);
    expect(!$("confirm").hidden, "the first Escape did not show the confirmation");
    expect(/1 note not sent/.test($("confirm").textContent), "the confirmation says: " + $("confirm").textContent);
    await sleep(ESCAPE_PAUSE_MS);
    const s = await ownSession();
    expect(s.overlay === true && !$("confirm").hidden, "the page did not stay open after the first Escape");
    escape();
  }

  async function modeEarlier() {
    const s = await waitForFit();
    const p = block("h2:Rollout/p1");
    const next = p.nextElementSibling;
    const rep = report(s);
    rep.asides = document.querySelectorAll("aside.earlier").length;
    rep.afterParagraph = !!next && next.matches("aside.earlier");
    rep.asideText = next ? next.textContent : "";
    await clickBlock("h2:Rollout/li2");
    writeNote(JSON.stringify(rep));
    $("send").click();
  }

  const MODES = {
    notes: modeNotes,
    long: modeLong,
    deadline: modeDeadline,
    escape: modeEscape,
    earlier: modeEarlier,
  };

  // Report a failed step as a note, so that the test shows the reason.
  async function fail(e) {
    try {
      if ($("card").hidden) {
        window.getSelection().removeAllRanges();
        document.querySelector("[data-at]").dispatchEvent(
          new MouseEvent("mouseup", { bubbles: true, cancelable: true })
        );
        await sleep(200);
      }
      writeNote("scenario error: " + e);
      $("send").click();
    } catch (e2) {
      // nothing more to do
    }
  }

  const fn = MODES[MODE];
  if (!fn) {
    fail("unknown mode " + MODE);
  } else {
    fn().catch(fail);
  }
})();
