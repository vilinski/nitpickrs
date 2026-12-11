(function () {
	"use strict";
	const $ = (id) => document.getElementById(id);
	const main = $("review");
	const doc = $("doc");
	const card = $("card");
	const cardQuote = $("card-quote");
	const cardNote = $("card-note");
	const queueEl = $("queue");
	const confirmEl = $("confirm");
	const sendBtn = $("send");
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

	// An element; the text is never markup. The icon is a symbol of the page.
	function el(tag, cls, text, icon) {
		const x = document.createElement(tag);
		x.className = cls;
		if (text) { x.textContent = text; }
		if (icon) { x.innerHTML = '<svg aria-hidden="true"><use href="#i-' + icon + '"/></svg>'; }
		return x;
	}

	// The name of the section of a block, or an empty string.
	function nameOf(block) {
		const s = block.closest("section");
		return (s && s.getAttribute("data-name")) || "";
	}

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
		const list = notes.map((e) => (s && open.entry === e ? s : e.note));
		if (s && !open.entry) { list.push(s); }
		return list;
	}

	// A block with a note in the queue has the class "noted".
	function mark(block) {
		block.classList.toggle(NOTED, notes.some((e) => e.block === block));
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
		$("note-count").textContent = plural(n);
		sendBtn.textContent = n === 0 ? "Send without notes" : "Send " + plural(n);
	}

	// An icon button.
	function tool(cls, icon, title, text, click) {
		const b = el("button", cls, "", icon);
		b.type = "button";
		b.title = title;
		b.setAttribute("aria-label", text);
		b.addEventListener("click", click);
		return b;
	}

	function renderQueue() {
		queueEl.textContent = "";
		notes.forEach((e, i) => {
			const n = e.note;
			const name = nameOf(e.block);
			// A quote that is not the text of the block comes from a text selection.
			const li = el("li", "", "", n.quote && n.quote !== e.block.getAttribute("data-q") ? "quote" : "note");
			if (name) { li.appendChild(el("span", "label", name)); }
			const t = el("span", "text");
			if (n.quote && n.quote !== name) { t.appendChild(el("span", "q", n.quote)); }
			t.appendChild(el("span", "n", n.note));
			li.appendChild(t);
			li.appendChild(tool("ed", "edit", "Edit", "Edit note " + (i + 1), () => {
				openCard(e.block, e.note.quote || "");
				card.scrollIntoView({ block: "center" });
			}));
			li.appendChild(tool("rm", "remove", "Delete", "Remove note " + (i + 1), () => {
				notes.splice(notes.indexOf(e), 1);
				if (open && open.entry === e) { closeCard(); }
				mark(e.block);
				hideConfirm();
				renderQueue();
			}));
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
		const entry = notes.find((e) => e.block === block && (e.note.quote || "") === quote) || null;
		open = { block: block, at: block.getAttribute("data-at"), quote: quote, entry: entry };
		block.classList.add(HERE);
		const name = nameOf(block);
		$("card-at").textContent = name === quote ? "" : name;
		cardQuote.textContent = quote;
		cardNote.placeholder = quote ? "Write a note on “" + quote + "”…" : "Write a note…";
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
		nitpick.call("session.overlay.submit", { value: JSON.stringify({ done: done, notes: all() }) },
			"send the notes", "Send failed: ", () => { sent = false; });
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

	doc.addEventListener("mouseup", (e) => {
		const target = e.target;
		if (!target.closest || target.closest("#card, .earlier, a, .block-marker")) { return; }
		// A click clears an old selection only after the event.
		setTimeout(() => { pick(target); }, 0);
	});

	// The button of a section opens the card of its first block. No selection is used.
	doc.addEventListener("click", (e) => {
		const marker = e.target.closest && e.target.closest(".block-marker");
		const first = marker && marker.closest("section").querySelector("[data-at]");
		if (first) { openCard(first, first.getAttribute("data-q") || ""); }
	});

	cardAdd.addEventListener("click", add);
	$("card-cancel").addEventListener("click", () => {
		hideConfirm();
		closeCard();
	});
	cardNote.addEventListener("input", label);
	sendBtn.addEventListener("click", () => {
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

	document.addEventListener("keydown", (e) => {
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
		["keydown", "input", "mousedown", "selectionchange", "scroll", "wheel"].forEach((type) => {
			document.addEventListener(type, () => { last = performance.now(); }, { capture: true, passive: true });
		});
		if (due < Infinity || limit < Infinity) {
			// The time left runs to the nearer end: the deadline or the idle time.
			const show = (now) => {
				const s = Math.max(0, Math.ceil((Math.min(due, last + limit) - now) / 1000));
				$("countdown-text").textContent = Math.floor(s / 60) + ":" + String(s % 60).padStart(2, "0") + " left";
			};
			$("countdown").hidden = false;
			show(last);
			setInterval(() => {
				const now = performance.now();
				show(now);
				if (now - last >= limit || (now >= due && all().length > 0)) { submit(false); }
			}, 500);
		}
	}
	renderQueue();
	nitpick.watchSize();
})();
