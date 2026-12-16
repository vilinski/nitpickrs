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

	// The elements of a diagram with the same address: an edge and its label, or the 2 boxes of a
	// participant. The first one stands for all of them.
	function twins(b) {
		const svg = b.ownerSVGElement;
		const at = b.getAttribute("data-at");
		return svg ? [...svg.querySelectorAll("[data-at]")].filter((x) => x.getAttribute("data-at") === at) : [b];
	}

	// The shapes of a node: the transparent box of the node lies over them.
	function shapes(b) {
		if (!b.sh) {
			const all = [...b.ownerSVGElement.querySelectorAll("rect,ellipse,polygon,circle,path")]
				.filter((x) => !x.hasAttribute("data-at") && !x.closest(".edge,defs,.dot"));
			b.sh = [];
			twins(b).forEach((h) => {
				const r = h.getBBox();
				all.forEach((x) => {
					const q = x.getBBox();
					const cx = q.x + q.width / 2 - r.x;
					const cy = q.y + q.height / 2 - r.y;
					if (cx > 0 && cx < r.width && cy > 0 && cy < r.height && q.width > r.width / 2 && q.width < r.width + 2) { b.sh.push(x); }
				});
			});
		}
		return b.sh;
	}

	// Sets a class on the shapes of a node: "hov" under the pointer, "sel" for the open card.
	function paint(b, cls, on) {
		if (b && b.classList.contains("node-hit")) { shapes(b).forEach((x) => x.classList.toggle(cls, on)); }
	}

	function here(on) {
		if (!open) { return; }
		open.block.classList.toggle(HERE, on);
		paint(open.block, "sel", on);
	}

	// A block with a note in the queue has the class "noted". A node or an edge also gets a dot:
	// on the top right corner of the box, or at the middle of the path.
	function mark(block) {
		const on = notes.some((e) => e.block === block);
		block.classList.toggle(NOTED, on);
		const svg = block.ownerSVGElement;
		if (!svg) { return; }
		if (block.dot) { block.dot.remove(); block.dot = null; }
		if (!on) { return; }
		const p = block.querySelector(".edgePath");
		const r = p ? p.getPointAtLength(p.getTotalLength() / 2) : block.getBBox();
		const d = document.createElementNS(svg.namespaceURI, "circle");
		const set = { class: "dot", cx: p ? r.x : r.x + r.width, cy: r.y, r: 4, fill: "#56c5c7" };
		Object.keys(set).forEach((k) => d.setAttribute(k, set[k]));
		// A click on the dot acts on its node or edge.
		d.it = block;
		svg.appendChild(d);
		block.dot = d;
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
		here(false);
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
			// The card of a node or an edge goes below the diagram.
			const b = block.closest(".diagram-block") || block;
			b.parentNode.insertBefore(card, b.nextSibling);
		}
	}

	function openCard(block, quote) {
		hideConfirm();
		commit();
		here(false);
		// The same block and quote as a queued note: the card edits that note.
		const entry = notes.find((e) => e.block === block && (e.note.quote || "") === quote) || null;
		open = { block: block, at: block.getAttribute("data-at"), quote: quote, entry: entry };
		here(true);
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
			// A selection in a diagram counts as a click.
			if (!el.closest("svg")) {
				if (block) { openCard(block, text); }
				return;
			}
		}
		const block = target.closest("[data-at]");
		if (block) {
			const b = twins(block)[0];
			openCard(b, b.getAttribute("data-q") || "");
		}
	}

	// The node under the pointer lights up.
	let hov = null;
	document.addEventListener("mouseover", (e) => {
		const t = e.target.it || e.target;
		const n = t.classList && t.classList.contains("node-hit") ? twins(t)[0] : null;
		if (n !== hov) {
			paint(hov, "hov", false);
			paint(n, "hov", true);
			hov = n;
		}
	});

	doc.addEventListener("mouseup", (e) => {
		const target = e.target.it || e.target;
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
