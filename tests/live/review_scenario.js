// Scenario for the live test of the `review` page. The harness replaces the two placeholders, puts
// prelude.js (the shared helpers) in front of it and the wrapper of `agtermctl` appends the result to the page file, after `</html>`.
// It runs inside the real page, in the web view of a real agterm session.
// setTimeout is used on purpose: a hidden web view may not draw frames (no requestAnimationFrame)
// and may not fire a ResizeObserver.
// The reports go out as the text of a note, because that text reaches stdout of `nitpickrs review`.
// The scenario clicks and presses buttons by script (`mouseup`, `click`). It measures the real
// layout of the page, but it does not prove the behaviour of a real mouse or a real keyboard.
(function () {
  "use strict";
  // notes, long, deadline, escape, earlier, idle, typing, blocks, edit, look, diagram, diagramNotes:
  // see MODES. "theme:<last>" and "themeStored:<value>": see modeTheme and modeThemeStored.
  const MODE = "__MODE__";
  const { FIT_WAIT_MS, sleep, ownSession, zoomOf, bodyHeight, waitForFit, themeRun, themeStored } = npLive;
  const STEP_WAIT_MS = 4000;
  // The time between the first and the second Escape of the mode "escape". The test checks it.
  const ESCAPE_PAUSE_MS = 4000;

  const $ = function (id) { return document.getElementById(id); };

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

  function badgeOf(aside) {
    const b = aside ? aside.querySelector(".tag") : null;
    return b ? b.textContent : null;
  }

  // The earlier notes of tests/fixtures/live-notes.json: one at its paragraph, one with a changed
  // text in the item li1, one without a block (the list `#orphans`).
  async function modeEarlier() {
    const s = await waitForFit();
    const p = block("h2:Rollout/p1");
    const li1 = block("h2:Rollout/li1");
    const next = p.nextElementSibling;
    const inLi1 = li1.querySelector("aside.earlier");
    const orphans = $("orphans");
    const rep = report(s);
    rep.asides = document.querySelectorAll("aside.earlier").length;
    rep.afterParagraph = !!next && next.matches("aside.earlier");
    rep.asideText = next ? next.textContent : "";
    rep.paragraphBadge = badgeOf(next);
    rep.li1Badge = badgeOf(inLi1);
    rep.li1Text = inLi1 ? inLi1.textContent : "";
    rep.orphans = !!orphans;
    rep.orphansBeforeDoc = !!orphans
      && !!(orphans.compareDocumentPosition($("doc")) & Node.DOCUMENT_POSITION_FOLLOWING);
    rep.orphansText = orphans ? orphans.textContent : "";
    rep.notedBefore = document.querySelectorAll(".noted").length;
    // A click on an earlier note, on its text and on its badge, opens no card.
    for (const el of document.querySelectorAll("aside.earlier .n, aside.earlier .badge")) {
      el.dispatchEvent(new MouseEvent("mouseup", { bubbles: true, cancelable: true }));
    }
    await sleep(300);
    rep.cardAfterEarlierClick = !$("card").hidden;
    await clickBlock("h2:Rollout/li2");
    writeNote(JSON.stringify(rep));
    $("send").click();
  }

  // The button of the section with this name.
  function marker(name) {
    const b = document.querySelector('section[data-name="' + name + '"] .block-marker');
    if (!b) { throw new Error("no button of the section " + name); }
    return b;
  }

  // The look of the page: the number of notes, the time left, the button of a section, the line of a
  // section with a note, and a quote over two code lines. The report is the text of the second note.
  async function modeLook() {
    const rep = report(await waitForFit());
    rep.countStart = $("note-count").textContent;
    const clock = $("countdown");
    rep.countdownShown = !clock.hidden && clock.getBoundingClientRect().width > 0;
    rep.countdownText = $("countdown-text").textContent;
    const button = marker("Rollout");
    rep.buttonWidth = button.getBoundingClientRect().width;
    const section = button.closest("section");
    rep.lineBefore = getComputedStyle(section, "::before").content;
    button.click();
    await until("the card of the section button opens", function () { return !$("card").hidden; });
    rep.cardQuote = $("card-quote").textContent;
    writeNote("note for the heading");
    $("card-add").click();
    rep.countAfterAdd = $("note-count").textContent;
    rep.lineAfter = getComputedStyle(section, "::before").content;
    const row = $("queue").children[0];
    rep.rowLabel = row.querySelector(".label").textContent;
    rep.rowHasQuote = !!row.querySelector(".q");
    // From the first to the second line of the code block: the numbers come from CSS.
    const lines = block("h2:Rollout/code1").querySelectorAll(".code-line");
    expect(lines.length === 2, "the code block has " + lines.length + " lines");
    const range = document.createRange();
    range.setStart(lines[0].firstChild, 0);
    range.setEnd(lines[1].firstChild, lines[1].firstChild.data.length);
    const sel = window.getSelection();
    sel.removeAllRanges();
    sel.addRange(range);
    rep.selectionText = sel.toString();
    lines[0].dispatchEvent(new MouseEvent("mouseup", { bubbles: true, cancelable: true }));
    await until("the card of the code lines opens", function () {
      return !$("card").hidden && $("card-quote").textContent !== "Rollout";
    });
    rep.codeQuote = $("card-quote").textContent;
    writeNote("note for the code");
    rep.countStarted = $("note-count").textContent;
    rep.sendLabel = $("send").textContent;
    writeNote(JSON.stringify(rep));
    $("send").click();
  }

  // Queue one note, then do nothing: the page sends it itself after the idle time.
  // No waitForFit here: the idle time already runs.
  async function modeIdle() {
    await clickBlock("h2:Rollout/li1");
    writeNote("left in the queue");
    $("card-add").click();
    expect($("card").hidden && $("queue").children.length === 1, "Add note did not queue the note");
  }

  // The number of writes of the mode "typing" and the pause between them. 8 writes with 1 s
  // between them last 7 s, longer than the `--idle` 4 of the test.
  const TYPING_WRITES = 8;
  const TYPING_PAUSE_MS = 1000;

  // Type into the card at a steady pace and stop. Every write is activity, so the page must stay
  // open for longer than the idle time, then send the started note after the last write.
  // No waitForFit here: the idle time already runs.
  async function modeTyping() {
    await clickBlock("h2:Rollout/li1");
    let firstMs = 0;
    let prevMs = 0;
    let maxGapMs = 0;
    for (let writes = 1; writes <= TYPING_WRITES; writes += 1) {
      if (writes > 1) { await sleep(TYPING_PAUSE_MS); }
      const lastMs = Date.now();
      if (writes === 1) { firstMs = lastMs; } else { maxGapMs = Math.max(maxGapMs, lastMs - prevMs); }
      prevMs = lastMs;
      writeNote(JSON.stringify({ writes: writes, firstMs: firstMs, lastMs: lastMs, maxGapMs: maxGapMs }));
    }
    // Nothing more: the card stays open and the page sends the started note itself.
  }

  // The design marks an open card with a background and a noted block with a bar at its section.
  function hasBackground(b) { return getComputedStyle(b).backgroundColor !== "rgba(0, 0, 0, 0)"; }
  function sectionBar(b) {
    const sec = b.closest(".block");
    return !!sec && getComputedStyle(sec, "::before").content !== "none";
  }

  // The most that the card may be below its anchor, in CSS px. Measured in the real panel: the gap
  // is the card margin, 8-9 px, below a heading, paragraph, table or code block. For a list item it
  // is the first text line plus that margin, 30 px. 40 px leaves room for a taller line and still
  // fails when the card lands behind a long sibling or at the end of the document.
  const CARD_GAP_MAX = 40;
  const EPS = 0.5;

  // The card is at `b`: it is in the right place in the tree and on the screen.
  function expectCardAt(at, b) {
    const card = $("card");
    const c = card.getBoundingClientRect();
    let top;
    let where;
    if (b.tagName === "LI") {
      const list = b.querySelector(":scope > ul, :scope > ol");
      expect(!!list, at + " has no nested list");
      expect(card.parentElement === b && card.nextElementSibling === list,
        "the card of " + at + " is not directly before the nested list");
      top = b.getBoundingClientRect().top;
      where = "the top of the item";
      expect(c.bottom <= list.getBoundingClientRect().top + EPS,
        "the card of " + at + " reaches into the nested list: " + c.bottom + " > " + list.getBoundingClientRect().top);
    } else if (b.tagName === "TR") {
      // The table is in a wrapper that scrolls, so the card is after the wrapper.
      const table = b.closest(".table-wrap");
      expect(!!table, at + " has no table wrapper");
      expect(card === table.nextElementSibling, "the card of " + at + " is not directly after its table");
      top = table.getBoundingClientRect().bottom;
      where = "the bottom of the table";
    } else {
      expect(card === b.nextElementSibling, "the card of " + at + " is not directly after the block");
      top = b.getBoundingClientRect().bottom;
      where = "the bottom of the block";
    }
    expect(c.top >= top - EPS, "the card of " + at + " is above " + where + ": " + c.top + " < " + top);
    expect(c.top <= top + CARD_GAP_MAX,
      "the card of " + at + " is " + (c.top - top) + " px below " + where);
  }

  function expectNoted(at, noted) {
    const b = block(at);
    expect(b.classList.contains("noted") === noted,
      at + (noted ? " has no class noted" : " has the class noted"));
    // The bar belongs to the section: it stays while another block of the section has a note.
    const sec = b.closest(".block");
    const want = !!sec && (sec.classList.contains("noted") || !!sec.querySelector(".noted"));
    expect(!noted || want, at + " has a note but its section has none");
    expect(sectionBar(b) === want,
      "the section of " + at + (want ? " has no bar" : " has a bar without a note"));
  }

  function rowOf(text) {
    const rows = Array.from($("queue").children);
    const row = rows.find(function (li) { return li.querySelector(".n").textContent === text; });
    if (!row) { throw new Error("no queue row " + text); }
    return row;
  }

  const BLOCKS = [
    { at: "h2:Rollout", quote: "Rollout" },
    { at: "h1:Plan/p1", prefix: "Overview of the plan" },
    { at: "h2:Rollout/li1", quote: "Prepare" },
    { at: "h2:Rollout/tr2", quote: "a 1 x" },
    { at: "h2:Rollout/code2", quote: "indented code" },
  ];
  const UNNOTED = ["h2:Rollout/li2", "h2:Rollout/p1", "h2:Rollout/tr1", "h2:Rollout/tr3"];

  // Click five kinds of block: the card, its place, the marker, removing a note, Send.
  async function modeBlocks() {
    await waitForSettled();
    for (let i = 0; i < BLOCKS.length; i += 1) {
      const t = BLOCKS[i];
      const b = await clickBlock(t.at);
      expect(b.classList.contains("card-here"), t.at + " has no class card-here");
      expect(hasBackground(b), t.at + " has no background while its card is open");
      const q = $("card-quote").textContent;
      expect(t.quote !== undefined ? q === t.quote : q.startsWith(t.prefix),
        "the quote of " + t.at + " is " + q);
      expectCardAt(t.at, b);
      writeNote("note " + t.at);
      $("card-add").click();
      expect($("card").hidden && $("queue").children.length === i + 1, "Add note did not queue " + t.at);
      expect(!b.classList.contains("card-here"), t.at + " keeps the class card-here after Add note");
    }
    BLOCKS.forEach(function (t) { expectNoted(t.at, true); });
    UNNOTED.forEach(function (at) { expectNoted(at, false); });
    expect(document.querySelectorAll(".noted").length === BLOCKS.length, "the page has another noted block");

    rowOf("note h1:Plan/p1").querySelector(".rm").click();
    expect($("queue").children.length === BLOCKS.length - 1, "the queue has not four rows");
    expectNoted("h1:Plan/p1", false);
    BLOCKS.filter(function (t) { return t.at !== "h1:Plan/p1"; })
      .forEach(function (t) { expectNoted(t.at, true); });
    $("send").click();
  }

  // Edit a queued note with the button Edit and with a click on its block.
  async function modeEdit() {
    await waitForSettled();
    const li1 = await clickBlock("h2:Rollout/li1");
    writeNote("first");
    $("card-add").click();
    await clickBlock("h2:Rollout/li2");
    writeNote("second");
    $("card-add").click();
    expect($("queue").children.length === 2, "the queue has not two rows");

    rowOf("first").querySelector(".ed").click();
    expect(!$("card").hidden && li1.classList.contains("card-here"), "Edit did not open the card at li1");
    // This document has no nested list, so the card is the last child of the item.
    expect($("card").parentElement === li1, "the card is not inside li1");
    expect($("card-note").value === "first", "the card holds " + $("card-note").value);
    expect($("card-add").textContent === "Save note", "the button says " + $("card-add").textContent);
    writeNote("first edited");
    $("card-add").click();
    expect($("card").hidden, "Save note did not close the card");
    expect($("queue").children.length === 2, "Save note changed the number of rows");
    expect($("queue").children[0].querySelector(".n").textContent === "first edited",
      "the first row shows " + $("queue").children[0].querySelector(".n").textContent);

    await clickBlock("h2:Rollout/li1");
    expect($("card-note").value === "first edited", "the click opened the card with " + $("card-note").value);
    expect($("card-add").textContent === "Save note", "the button says " + $("card-add").textContent);
    expect($("queue").children.length === 2, "the click added a row");
    writeNote("first edited twice");
    // The card stays open: Send takes the started text in place of the old one.
    $("send").click();
  }

  // ---- diagramNotes: tests/fixtures/live-diagram-notes.md with tests/fixtures/live-diagram-notes.json ----

  const FLOW = "h2:Flow/diagram1";
  // The fill of a rectangle node: the cleaner writes the blue scheme color of its shape.
  // The scenario finds a box by it, not by a class of the page script.
  const NODE_FILL = "var(--dg-bf)";

  function dots() { return Array.from(document.querySelectorAll("#doc svg .dot")); }

  // The box of the node at this address: the shape with the node fill under the hit box.
  function nodeBox(id) {
    const h = block(FLOW + "/node:" + id).getBBox();
    const box = Array.from(document.querySelectorAll('#doc svg [fill="' + NODE_FILL + '"]')).find(function (x) {
      const b = x.getBBox();
      const cx = b.x + b.width / 2;
      const cy = b.y + b.height / 2;
      return cx > h.x && cx < h.x + h.width && cy > h.y && cy < h.y + h.height;
    });
    if (!box) { throw new Error("no box of the node " + id); }
    return box;
  }

  function colors(el) {
    const c = getComputedStyle(el);
    return { fill: c.fill, stroke: c.stroke, strokeWidth: c.strokeWidth };
  }

  // Each dot, with its fill, its radius and its distance to a place.
  function dotAt(x, y) {
    const d = dots().find(function (c) {
      const b = c.getBBox();
      return Math.hypot(b.x + b.width / 2 - x, b.y + b.height / 2 - y) <= 1.5;
    });
    return d ? { fill: getComputedStyle(d).fill, r: d.r.baseVal.value } : null;
  }

  function nodeCorner(id) {
    const b = nodeBox(id).getBBox();
    return [b.x + b.width, b.y];
  }

  function edgeMiddle(at) {
    const p = block(at).querySelector(".edgePath");
    const m = p.getPointAtLength(p.getTotalLength() / 2);
    return [m.x, m.y];
  }

  function up(el) {
    window.getSelection().removeAllRanges();
    el.dispatchEvent(new MouseEvent("mouseup", { bubbles: true, cancelable: true }));
  }

  function over(el) { el.dispatchEvent(new MouseEvent("mouseover", { bubbles: true })); }

  // A click on `el` opens the card with `quote`, directly below the diagram.
  async function openAt(el, quote) {
    up(el);
    await until("the card of " + quote + " opens", function () {
      return !$("card").hidden && $("card-quote").textContent === quote;
    });
    const dg = block(FLOW);
    expect($("card") === dg.nextElementSibling, "the card of " + quote + " is not directly after the diagram");
    const gap = $("card").getBoundingClientRect().top - dg.getBoundingClientRect().bottom;
    expect(gap >= -EPS && gap <= CARD_GAP_MAX, "the card of " + quote + " is " + gap + " px below the diagram");
  }

  function queueNote(text) {
    writeNote(text);
    $("card-add").click();
    expect($("card").hidden, "Add note did not close the card of " + text);
  }

  async function modeDiagramNotes() {
    await waitForSettled();
    const rep = {};
    // The test expects the colors of this theme.
    rep.dark = matchMedia("(prefers-color-scheme: dark)").matches;
    const dg = block(FLOW);
    const svg = dg.querySelector("svg");
    const edge = FLOW + "/edge:Review->Fix";
    // The earlier notes: at their nodes and at the whole diagram, below the diagram, no dot.
    const asides = [];
    for (let a = dg.nextElementSibling; a && a.matches("aside.earlier"); a = a.nextElementSibling) {
      asides.push({ q: a.querySelector(".q").textContent, badge: badgeOf(a) });
    }
    rep.asides = asides;
    rep.dotsStart = dots().length;
    rep.notedStart = document.querySelectorAll(".noted").length;

    // The computed colors: a plain node, a node under the pointer, the node of the open card.
    rep.plain = colors(nodeBox("Draft"));
    over(block(FLOW + "/node:Draft"));
    rep.hover = colors(nodeBox("Draft"));
    over(block("h2:Flow/p1"));
    rep.afterHover = colors(nodeBox("Draft"));
    await openAt(block(FLOW + "/node:Fix"), "Fix plan");
    rep.open = colors(nodeBox("Fix"));
    rep.dotsOpen = dots().length;
    $("card-cancel").click();
    rep.afterOpen = colors(nodeBox("Fix"));

    // A click on a node and on the label of an edge.
    await openAt(block(FLOW + "/node:Review"), "Review plan");
    queueNote("node note");
    await openAt(block(edge).parentNode.querySelector('.edgeLabel[data-at="' + edge + '"] text'), "notes");
    queueNote("edge note");
    rep.rows = Array.from($("queue").children).map(function (li) {
      return [li.querySelector(".label").textContent, li.querySelector(".q").textContent];
    });
    const corner = nodeCorner("Review");
    const middle = edgeMiddle(edge);
    rep.dots = dots().length;
    rep.nodeDot = dotAt(corner[0], corner[1]);
    rep.edgeDot = dotAt(middle[0], middle[1]);

    // Remove of the node note takes its dot away, the dot of the edge stays.
    rowOf("node note").querySelector(".rm").click();
    rep.removed = { dots: dots().length, node: dotAt(corner[0], corner[1]), edge: dotAt(middle[0], middle[1]) };

    // A click on the dot of the edge opens its note.
    const edgeDot = dots()[0];
    up(edgeDot);
    await until("the card of the edge dot opens", function () { return !$("card").hidden; });
    rep.dotClick = { quote: $("card-quote").textContent, note: $("card-note").value };
    $("card-cancel").click();

    // The node note again, then a note on the whole diagram from the free area.
    await openAt(block(FLOW + "/node:Review"), "Review plan");
    queueNote("node note");
    const free = svg.firstElementChild;
    expect(!free.hasAttribute("data-at"), "the first shape of the diagram has an address");
    up(free);
    await until("the card of the whole diagram opens", function () {
      return !$("card").hidden && dg.classList.contains("card-here");
    });
    rep.freeQuote = $("card-quote").textContent;
    writeNote("whole note");
    $("card-add").click();
    rep.dotsWhole = dots().length;
    rep.wholeNoted = dg.classList.contains("noted");

    await openAt(block(FLOW + "/node:Draft"), "Write plan");
    writeNote(JSON.stringify(rep));
    $("send").click();
  }

  // The real hit test of the web view on a diamond node: its center picks the node,
  // a corner of its box (outside the diamond) picks the whole diagram.
  async function modeDiagram() {
    await waitForSettled();
    const node = block("h2:Flow/diagram1/node:A");
    node.scrollIntoView({ block: "center" });
    await sleep(200);
    const r = node.querySelector("polygon").getBoundingClientRect();
    expect(r.width > 10 && r.height > 10, "the diamond has the size " + r.width + "x" + r.height);
    const center = document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2);
    const corner = document.elementFromPoint(r.left + 2, r.top + 2);
    const atOf = function (el) {
      const b = el && el.closest("[data-at]");
      return b ? b.getAttribute("data-at") : "none";
    };
    expect(atOf(center) === "h2:Flow/diagram1/node:A", "the center picks " + atOf(center));
    expect(atOf(corner) === "h2:Flow/diagram1", "the corner of the box picks " + atOf(corner));
    for (const el of [center, corner]) {
      window.getSelection().removeAllRanges();
      el.dispatchEvent(new MouseEvent("mouseup", { bubbles: true, cancelable: true }));
      await until("the card of " + atOf(el) + " opens", function () { return !$("card").hidden; });
      writeNote("note " + atOf(el));
      $("card-add").click();
    }
    expect($("queue").children.length === 2, "the queue has not two rows");
    $("send").click();
  }

  // ---- theme: tests/fixtures/live-diagram-theme.md without earlier notes ----

  // The first shape in the group of the node `id`.
  function shapeOf(id) {
    return block(FLOW + "/node:" + id).querySelector(":scope > :not(text)");
  }

  // The elements whose colors the theme test compares: a blue node, a green cylinder, a node
  // with author colors, an edge label and a dot.
  const THEME_PROBES = {
    node: function () { return nodeBox("Fix"); },
    cylinder: function () { return shapeOf("Store"); },
    author: function () { return shapeOf("Owner"); },
    edgeLabel: function () { return document.querySelector('#doc svg text[fill="var(--dg-lt)"]'); },
    dot: function () { return dots()[0]; },
  };

  // A queued note with a dot, an open card with a draft and a scroll position must survive
  // each choice in the theme menu: the theme changes without a reload.
  async function modeTheme(last) {
    await waitForSettled();
    up(block(FLOW + "/node:Draft"));
    await until("the card of Draft opens", function () { return !$("card").hidden; });
    queueNote("queued");
    await clickBlock("h2:Flow/p1");
    writeNote("draft");
    window.scrollTo(0, 40);
    const scrollY = window.scrollY;
    const rep = await themeRun(THEME_PROBES, last);
    rep.kept = {
      card: !$("card").hidden,
      draft: $("card-note").value,
      queue: $("queue").children.length,
      dots: dots().length,
      // The page must scroll at the start, so that a jump to the top shows.
      scrollY: scrollY > 0 && window.scrollY === scrollY,
    };
    writeNote(JSON.stringify(rep));
    $("send").click();
  }

  async function modeThemeStored(original) {
    const rep = themeStored(THEME_PROBES, original);
    await waitForSettled();
    await clickBlock("h2:Flow/p1");
    writeNote(JSON.stringify(rep));
    $("send").click();
  }

  const MODES = {
    pause: async function () {
      $("countdown").click();
      await sleep(5000);
      expect($("countdown-text").textContent.endsWith(" paused"), "missing pause");
      $("countdown").click();
    },
    schedule: async function () {
      await waitForSettled();
      for (const id of ["1/node:1:Week 1","2/node:gantt_1"]) {
        const at = "h2:Schedule/diagram"+id;
        const el = await clickBlock(at);
        writeNote("note "+at);
        $("card-add").click();
        expect(el.dot && el.dot.it === el,"missing dot for "+at);
      }
      $("send").click();
    },
    look: modeLook,
    notes: modeNotes,
    long: modeLong,
    deadline: modeDeadline,
    escape: modeEscape,
    earlier: modeEarlier,
    idle: modeIdle,
    typing: modeTyping,
    blocks: modeBlocks,
    edit: modeEdit,
    diagram: modeDiagram,
    diagramNotes: modeDiagramNotes,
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

  const colon = MODE.indexOf(":");
  const THEME_MODES = { theme: modeTheme, themeStored: modeThemeStored };
  const fn = colon > 0
    ? THEME_MODES[MODE.slice(0, colon)] && THEME_MODES[MODE.slice(0, colon)].bind(null, MODE.slice(colon + 1))
    : MODES[MODE];
  if (!fn) {
    fail("unknown mode " + MODE);
  } else {
    fn().catch(fail);
  }
})();
