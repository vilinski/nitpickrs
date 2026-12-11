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
  const HERE = "card-here";

  const notes = [];
  // The block of the open card: { block, at, quote }, or null.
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

  function all() {
    const s = started();
    return s ? notes.concat([s]) : notes.slice();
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
    notes.forEach(function (n, i) {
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
      const rm = document.createElement("button");
      rm.type = "button";
      rm.className = "rm";
      rm.textContent = "×";
      rm.setAttribute("aria-label", "Remove note " + (i + 1));
      rm.addEventListener("click", function () {
        notes.splice(notes.indexOf(n), 1);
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
    const s = started();
    if (!s) { cardNote.focus(); return; }
    notes.push(s);
    closeCard();
    renderQueue();
  }

  function place(block) {
    if (block.tagName === "LI") {
      block.insertBefore(card, block.querySelector(":scope > ul, :scope > ol"));
    } else if (block.tagName === "TR") {
      const table = block.closest("table");
      table.parentNode.insertBefore(card, table.nextSibling);
    } else {
      block.parentNode.insertBefore(card, block.nextSibling);
    }
  }

  function openCard(block, quote) {
    hideConfirm();
    const s = started();
    if (s) { notes.push(s); }
    if (open) { open.block.classList.remove(HERE); }
    open = { block: block, at: block.getAttribute("data-at"), quote: quote };
    block.classList.add(HERE);
    cardQuote.textContent = quote;
    cardNote.value = "";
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

  $("card-add").addEventListener("click", add);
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
    } else if (sent || notes.length === 0) {
      nitpick.dismiss();
    } else if (confirming) {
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

  // The page cannot send after the terminal closes it, so it sends its notes before the deadline.
  if (nitpick.host) {
    const t = parseFloat(main.getAttribute("data-timeout"));
    if (t > 0) {
      const due = Math.max(t - 2, t / 2) * 1000;
      setInterval(function () {
        if (!sent && performance.now() >= due && all().length > 0) { submit(false); }
      }, 500);
    }
  } else {
    err.textContent = "No terminal host found (window.agterm or window.ngterm).";
  }
  renderQueue();
  nitpick.watchSize();
})();
