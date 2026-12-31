(function () {
"use strict";
const { $, on } = nitpick;
const doc=$("doc");
const card=$("card");
const preview=$("preview");
const input=$("card-note");
const listEl=$("queue");
const promptBox=$("confirm");
const send=$("send");
const save=$("card-add");
const notes = [];
let open=null;
let sent=false;
let confirming=false;

function el(tag, cls, text, icon) {
	const x=document.createElement(tag);
	x.className = cls;
	if (text) x.textContent = text;
	if (icon) x.innerHTML = '<svg aria-hidden="true"><use href="#i-' + icon + '"/></svg>';
	return x;
}
const data=(x, name)=>x.getAttribute("data-" + name);
const nameOf=(b)=>{ const s=b.closest("section"); return (s && data(s, "name")) || ""; };
function started() {
	const text=open ? input.value.trim() : "";
	if (text === "") return null;
	const n={ at: open.at };
	if (open.quote !== "") n.quote = open.quote;
	n.note = text;
	return n;
}
function all() {
	const s=started();
	const list=notes.map((e)=>(s && open.entry === e ? s : e.note));
	if (s && !open.entry) list.push(s);
	return list;
}
const twins=(b)=>b.ownerSVGElement ? [...b.ownerSVGElement.querySelectorAll("[data-at]")].filter((x)=>data(x, "at") === data(b, "at")) : [b];
const here=(on)=>{ if (open) twins(open.block).forEach((x)=>x.classList.toggle("card-here", on)); };
function mark(block) {
	const on=notes.some((e)=>e.block === block);
	block.classList.toggle("noted", on);
	const svg=block.ownerSVGElement;
	if (!svg) return;
	if (block.dot) { block.dot.remove(); block.dot = null; }
	if (!on) return;
	const p=block.querySelector(".edgePath");
	const r=p ? p.getPointAtLength(p.getTotalLength() / 2) : block.getBBox();
	const d=document.createElementNS(svg.namespaceURI, "circle");
	const set={ class: "dot", cx: p ? r.x : r.x + r.width, cy: r.y, r: 4, fill: "var(--acc)" };
	for (const k in set) d.setAttribute(k, set[k]);
	d.it = block;
	svg.appendChild(d);
	block.dot = d;
}
function commit() {
	const s=started();
	if (!s || s.note === open.entry?.note.note) return;
	change();
	if (open.entry) open.entry.note = s;
	else { notes.push({ block: open.block, note: s }); mark(open.block); }
}
const reset=()=>{ confirming = false; promptBox.hidden = true; };
const plural=(n)=>n + (n === 1 ? " note" : " notes");
function label() {
	const n=all().length;
	$("note-count").textContent = plural(n);
	send.textContent = n ? "Send " + plural(n) : "Send without notes";
}
function tool(cls, icon, title, text, click) {
	const b=el("button", cls, "", icon);
	b.type = "button";
	b.title = title;
	b.setAttribute("aria-label", text);
	on(b, "click", click);
	return b;
}
function queue() {
	listEl.textContent = "";
	notes.forEach((e, i)=>{
		const n=e.note;
		const name=nameOf(e.block);
		const li=el("li", "", "", n.quote && n.quote !== data(e.block, "q") ? "quote" : "note");
		if (name) li.appendChild(el("span", "label", name));
		const t=el("span", "text");
		if (n.quote && n.quote !== name) t.appendChild(el("span", "q", n.quote));
		t.appendChild(el("span", "n", n.note));
		li.appendChild(t);
		li.appendChild(tool("ed", "edit", "Edit", "Edit note " + (i + 1), ()=>{
			openCard(e.block, e.note.quote || "");
			card.scrollIntoView({ block: "center" });
		}));
		li.appendChild(tool("rm", "remove", "Delete", "Remove note " + (i + 1), ()=>{
			notes.splice(notes.indexOf(e), 1);
			if (open && open.entry === e) closeCard();
			mark(e.block);
			reset();
			queue();
			change();
		}));
		listEl.appendChild(li);
	});
	label();
}
function closeCard() {
	reset();
	here(false);
	open = null;
	card.hidden = true;
	input.value = "";
	label();
}
function add() {
	if (!started()) { input.focus(); return; }
	commit();
	closeCard();
	queue();
}
function place(block) {
	if (block.tagName === "LI") {
		block.insertBefore(card, block.querySelector(":scope > ul, :scope > ol"));
	} else if (block.tagName === "TR") {
		const wrap=block.closest(".table-wrap");
		wrap.parentNode.insertBefore(card, wrap.nextSibling);
	} else {
		const b=block.closest(".diagram-block") || block;
		b.parentNode.insertBefore(card, b.nextSibling);
	}
}
function openCard(block, quote = data(block, "q") || "") {
	reset();
	commit();
	here(false);
	const entry=notes.find((e)=>e.block === block && (e.note.quote || "") === quote) || null;
	open = { block, at: data(block, "at"), quote, entry };
	here(true);
	const name=nameOf(block);
	$("card-at").textContent = name === quote ? "" : name;
	$("card-quote").textContent = quote;
	input.placeholder = block.tagName === "DETAILS" ? "Write a reply…" : quote ? "Write a note on “" + quote + "”…" : "Write a note…";
	input.value = entry ? entry.note.note : "";
	save.textContent = entry ? "Save note" : "Add note";
	place(block);
	card.hidden = false;
	queue();
	input.focus();
}
function submit(done) {
	if (sent) return;
	sent = true;
	const v={ done, notes: all() };
	if (!done && started()) {
		const i=open.entry ? notes.indexOf(open.entry) : notes.length;
		if (v.notes[i].note !== open.entry?.note.note) {
			v.draft = i;
			v.notes[i].note = input.value;
			v.previous = open.entry?.note.note;
		}
	}
	nitpick.submit(v, ()=>{ sent = false; });
}
function pick(target) {
	const sel=window.getSelection?.();
	const text=sel && !sel.isCollapsed && sel.rangeCount > 0 ? sel.toString().replace(/\s+/g, " ").trim() : "";
	if (text !== "") {
		const node=sel.getRangeAt(0).startContainer;
		const el=node.nodeType === 1 ? node : node.parentElement;
		if (!el || el.closest("#card, details")) return;
		const block=el.closest("[data-at]");
		if (!el.closest("svg")) {
			if (block) openCard(block, text);
			return;
		}
	}
	const block=target.closest("[data-at]");
	if (block) openCard(twins(block)[0]);
}
let hovered=[];
on(document, "mouseover", (e)=>{
	const b=(e.target.it || e.target).closest?.("[data-at]");
	hovered.forEach(x=>x.classList.remove("hov"));
	hovered = b?.ownerSVGElement ? twins(b) : [];
	hovered.forEach(x=>x.classList.add("hov"));
});
on(doc, "mouseup", (e)=>{
	const target=e.target.it || e.target;
	if (!target.closest || target.closest("#card, details, a, .block-marker")) return;
	setTimeout(()=>pick(target));
});
on(doc, "click", (e)=>{
	const b=e.target.closest?.(".block-marker, .reply");
	const to=b && (b.closest("details") || b.closest("section").querySelector('[tabindex="0"]'));
	if (to) openCard(to);
});
on(save, "click", add);
on($("card-cancel"), "click", closeCard);
on(input, "input", ()=>{ label(); change(); });
on(send, "click", ()=>{ reset(); submit(true); });
function onEscape() {
	if (preview?.checked) preview.checked=false;
	else if (open) closeCard();
	else if (sent || notes.length === 0 || confirming) {
		nitpick.dismiss();
	} else {
		confirming = true;
		promptBox.textContent = plural(notes.length) + " not sent. Press Escape again to close without sending";
		promptBox.hidden = false;
	}
}
on(document, "keydown", (e)=>{
	if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) {
		e.preventDefault();
		reset();
		if (preview?.checked) return;
		if (open) add(); else submit(true);
	} else if (e.key === "Enter") {
		const t=e.target;
		if (t && t.hasAttribute && t.hasAttribute("data-at")) {
			e.preventDefault();
			openCard(t);
		}
	} else if (e.key === "Escape") {
		if (e.isComposing) return;
		e.preventDefault();
		onEscape();
	}
});
try {
	const k=JSON.parse(data($("review"), "kept"));
	k.notes.forEach((n, i)=>{
		const b=[...doc.querySelectorAll("[data-at]")].find((x)=>data(x, "at") === n.at);
		if (!b) return;
		const text=n.note;
		if (i === k.draft) n.note = k.previous;
		if (n.note) {
			notes.push({ block: b, note: n });
			mark(b);
		}
		if (i === k.draft) {
			openCard(b, n.quote || "");
			input.value = text;
		}
	});
} catch (e) { /* nothing kept */ }
queue();
const change=nitpick.clock($("review"), ()=>submit(false));
nitpick.watchSize();
})();
