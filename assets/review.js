(function () {
  "use strict";
  const $ = function (id) { return document.getElementById(id); };
  const main = $("review");
  const doc = $("doc");
  const card = $("card");
  const cardQuote = $("card-quote");
  const cardNote = $("card-note");
  const queueEl = $("queue");
  const confirmEl = $("confirm");
  const sendBtn = $("send");
  const err = $("err");
  const cardAdd = $("card-add");
  const HERE = "card-here";
  const NOTED = "noted";

  // The queue: { block, note: { at, quote?, note } }. The block stays out of the sent notes.
  const notes = [];
  // The open card: { block, at, quote, entry }, or null. The entry is the queued note that it edits, or null.
  let open = null;
  let sent = false;
  let confirming = false;

  function clean(s) { return String(s).replace(/\s+/g, " ").trim(); }

  function started() {
    const text = open ? cardNote.value.trim() : "";
    if (text === "") { return null; }
    const n = { at: open.at };
    if (open.quote !== "") { n.quote = open.quote; }
    n.note = text;
    return n;
  }

  // The notes to send: an edited note keeps its place, a new started note goes last.
  function all() {
    const s = started();
    const list = notes.map(function (e) { return s && open.entry === e ? s : e.note; });
    if (s && !open.entry) { list.push(s); }
    return list;
  }

  // A block with a note in the queue has the class "noted".
  function mark(block) {
    if (notes.some(function (e) { return e.block === block; })) {
      block.classList.add(NOTED);
    } else {
      block.classList.remove(NOTED);
    }
  }

  // The started text replaces the edited note, or becomes a new one. A blank text changes nothing.
  function commit() {
    const s = started();
    if (!s) { return; }
    if (open.entry) {
      open.entry.note = s;
    } else {
      notes.push({ block: open.block, note: s });
      mark(open.block);
    }
  }

  function hideConfirm() {
    confirming = false;
    confirmEl.hidden = true;
  }

  function plural(n) { return n + (n === 1 ? " note" : " notes"); }

  function label() {
    const n = all().length;
    sendBtn.textContent = n === 0 ? "Send without notes" : "Send " + plural(n);
  }

  function renderQueue() {
    queueEl.textContent = "";
    notes.forEach(function (e, i) {
      const n = e.note;
      const li = document.createElement("li");
      if (n.quote) {
        const q = document.createElement("span");
        q.className = "q";
        q.textContent = n.quote;
        li.appendChild(q);
      }
      const t = document.createElement("span");
      t.className = "n";
      t.textContent = n.note;
      li.appendChild(t);
      const ed = document.createElement("button");
      ed.type = "button";
      ed.className = "ed";
      ed.textContent = "Edit";
      ed.setAttribute("aria-label", "Edit note " + (i + 1));
      ed.addEventListener("click", function () {
        openCard(e.block, e.note.quote || "");
        card.scrollIntoView({ block: "center" });
      });
      li.appendChild(ed);
      const rm = document.createElement("button");
      rm.type = "button";
      rm.className = "rm";
      rm.textContent = "×";
      rm.setAttribute("aria-label", "Remove note " + (i + 1));
      rm.addEventListener("click", function () {
        notes.splice(notes.indexOf(e), 1);
        if (open && open.entry === e) { closeCard(); }
        mark(e.block);
        hideConfirm();
        renderQueue();
      });
      li.appendChild(rm);
      queueEl.appendChild(li);
    });
    label();
  }

  function closeCard() {
    if (open) { open.block.classList.remove(HERE); }
    open = null;
    card.hidden = true;
    cardNote.value = "";
    label();
  }

  // The started text goes into the queue, then the card closes.
  function add() {
    if (!started()) { cardNote.focus(); return; }
    commit();
    closeCard();
    renderQueue();
  }

  function place(block) {
    if (block.tagName === "LI") {
      block.insertBefore(card, block.querySelector(":scope > ul, :scope > ol"));
    } else if (block.tagName === "TR") {
      // The wrapper scrolls, so the card goes after it, not into it.
      const wrap = block.closest(".table-wrap");
      wrap.parentNode.insertBefore(card, wrap.nextSibling);
    } else {
      block.parentNode.insertBefore(card, block.nextSibling);
    }
  }

  function openCard(block, quote) {
    hideConfirm();
    commit();
    if (open) { open.block.classList.remove(HERE); }
    // The same block and quote as a queued note: the card edits that note.
    const entry = notes.find(function (e) { return e.block === block && (e.note.quote || "") === quote; }) || null;
    open = { block: block, at: block.getAttribute("data-at"), quote: quote, entry: entry };
    block.classList.add(HERE);
    cardQuote.textContent = quote;
    cardNote.value = entry ? entry.note.note : "";
    cardAdd.textContent = entry ? "Save note" : "Add note";
    place(block);
    card.hidden = false;
    renderQueue();
    cardNote.focus();
  }

  function submit(done) {
    if (sent) { return; }
    sent = true;
    nitpick.call(
      "session.overlay.submit",
      { value: JSON.stringify({ done: done, notes: all() }) },
      "send the notes",
      "Send failed: ",
      function () { sent = false; }
    );
  }

  // The click or selection ends: find the block and the quote.
  function pick(target) {
    const sel = window.getSelection ? window.getSelection() : null;
    const text = sel && !sel.isCollapsed && sel.rangeCount > 0 ? clean(sel.toString()) : "";
    if (text !== "") {
      const node = sel.getRangeAt(0).startContainer;
      const el = node.nodeType === 1 ? node : node.parentElement;
      if (!el || el.closest("#card, .earlier")) { return; }
      const block = el.closest("[data-at]");
      if (block) { openCard(block, text); }
      return;
    }
    const block = target.closest("[data-at]");
    if (block) { openCard(block, block.getAttribute("data-q") || ""); }
  }

  doc.addEventListener("mouseup", function (e) {
    const target = e.target;
    if (!target.closest || target.closest("#card, .earlier, a")) { return; }
    // A click clears an old selection only after the event.
    setTimeout(function () { pick(target); }, 0);
  });

  cardAdd.addEventListener("click", add);
  $("card-cancel").addEventListener("click", function () {
    hideConfirm();
    closeCard();
  });
  cardNote.addEventListener("input", label);
  sendBtn.addEventListener("click", function () {
    hideConfirm();
    submit(true);
  });

  function onEscape() {
    if (open) {
      hideConfirm();
      closeCard();
    } else if (sent || notes.length === 0 || confirming) {
      nitpick.dismiss();
    } else {
      confirming = true;
      confirmEl.textContent = plural(notes.length) + " not sent. Press Escape again to close without sending";
      confirmEl.hidden = false;
    }
  }

  document.addEventListener("keydown", function (e) {
    if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) {
      e.preventDefault();
      hideConfirm();
      if (open) { add(); } else { submit(true); }
    } else if (e.key === "Enter") {
      const t = e.target;
      if (t && t.hasAttribute && t.hasAttribute("data-at")) {
        e.preventDefault();
        openCard(t, t.getAttribute("data-q") || "");
      }
    } else if (e.key === "Escape") {
      // While an input method composes text, Escape only cancels the composition.
      if (e.isComposing) { return; }
      e.preventDefault();
      onEscape();
    }
  });

  // The page cannot send after the terminal closes it, so it sends its notes itself:
  // shortly before the deadline (only with notes), and after the idle time (also without notes).
  if (nitpick.host) {
    const t = parseFloat(main.getAttribute("data-timeout"));
    const idle = parseFloat(main.getAttribute("data-idle"));
    const due = t > 0 ? (t - Math.min(10, t / 2)) * 1000 : Infinity;
    const limit = idle > 0 ? idle * 1000 : Infinity;
    let last = performance.now();
    // A scroll of an inner element does not bubble, so the listeners capture.
    ["keydown", "input", "mousedown", "selectionchange", "scroll", "wheel"].forEach(function (type) {
      document.addEventListener(type, function () { last = performance.now(); }, { capture: true, passive: true });
    });
    if (due < Infinity || limit < Infinity) {
      setInterval(function () {
        const now = performance.now();
        if (now - last >= limit || (now >= due && all().length > 0)) { submit(false); }
      }, 500);
    }
  }
  renderQueue();
  nitpick.watchSize();
})();
