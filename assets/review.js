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

	const notes = [];
	let open = null;
	let sent = false;
	let confirming = false;

	function el(tag, cls, text, icon) {
		const x = document.createElement(tag);
		x.className = cls;
		if (text) { x.textContent = text; }
		if (icon) { x.innerHTML = '<svg aria-hidden="true"><use href="#i-' + icon + '"/></svg>'; }
		return x;
	}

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

	function all() {
		const s = started();
		const list = notes.map((e) => (s && open.entry === e ? s : e.note));
		if (s && !open.entry) { list.push(s); }
		return list;
	}

	function twins(b) {
		const svg = b.ownerSVGElement;
		const at = b.getAttribute("data-at");
		return svg ? [...svg.querySelectorAll("[data-at]")].filter((x) => x.getAttribute("data-at") === at) : [b];
	}

	function paint(b, cls, on) {
		if (b) { twins(b).forEach((x) => x.classList.toggle(cls, on)); }
	}

	function here(on) {
		if (open) { paint(open.block, "card-here", on); }
	}

	function mark(block) {
		const on = notes.some((e) => e.block === block);
		block.classList.toggle("noted", on);
		const svg = block.ownerSVGElement;
		if (!svg) { return; }
		if (block.dot) { block.dot.remove(); block.dot = null; }
		if (!on) { return; }
		const p = block.querySelector(".edgePath");
		const r = p ? p.getPointAtLength(p.getTotalLength() / 2) : block.getBBox();
		const d = document.createElementNS(svg.namespaceURI, "circle");
		const set = { class: "dot", cx: p ? r.x : r.x + r.width, cy: r.y, r: 4, fill: "var(--acc)" };
		Object.keys(set).forEach((k) => d.setAttribute(k, set[k]));
		d.it = block;
		svg.appendChild(d);
		block.dot = d;
	}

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
			const b = block.closest(".diagram-block") || block;
			b.parentNode.insertBefore(card, b.nextSibling);
		}
	}

	function openCard(block, quote) {
		hideConfirm();
		commit();
		here(false);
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

	function pick(target) {
		const sel = window.getSelection ? window.getSelection() : null;
		const text = sel && !sel.isCollapsed && sel.rangeCount > 0 ? sel.toString().replace(/\s+/g, " ").trim() : "";
		if (text !== "") {
			const node = sel.getRangeAt(0).startContainer;
			const el = node.nodeType === 1 ? node : node.parentElement;
			if (!el || el.closest("#card, .earlier")) { return; }
			const block = el.closest("[data-at]");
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

	let hov = null;
	document.addEventListener("mouseover", (e) => {
		const t = e.target.it || e.target;
		const b = t.closest && t.closest("[data-at]");
		const n = b && b.ownerSVGElement ? twins(b)[0] : null;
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

	// The terminal closes the page at its deadline, so the page sends its notes itself before.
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
