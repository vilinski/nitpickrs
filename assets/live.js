(function () {
"use strict";
const { $, on } = nitpick;
const { data, twins, mark, place, watch } = blocks;
const doc=$("doc");
const clean=$("clean");
const preview=$("preview");
const approve=$("approve");
const say=$("say");
const AGENT={
	waits: ["The agent waits for your messages", ""],
	works: ["The agent works", "Your messages wait until the agent takes them"],
	silent: ["The agent is silent", "No call of the agent for more than 2 minutes. Your messages stay here"],
};
const STAGE={ sent: "Sent", taken: "The agent has it", missed: "The agent did not put this message into the plan", unsent: "Not sent" };
const LOST="No connection to nitpickrs. Your messages are not sent.";
// A talk is the field of 1 block with the messages that are not in the plan.
const talks=new Set();
// The messages that the server does not have yet.
let outbox=[];
let state={ rev: 0, version: 0, messages: [] };
let composing=false;
let confirming=false;
let over=false;

function el(tag, cls, text) {
	const x=document.createElement(tag);
	x.className = cls;
	if (text) x.textContent = text;
	return x;
}
function tell(text) {
	confirming = false;
	say.textContent = text;
	say.hidden = text === "";
}
const sleep=(ms)=>new Promise((done)=>setTimeout(done, ms));
const find=(at)=>[...doc.querySelectorAll("[data-at]")].find((x)=>data(x, "at") === at);
const written=(t)=>t.input.value.trim();
const unsent=()=>[...talks].find(written);
function grow(x) {
	x.style.height = "auto";
	x.style.height = x.scrollHeight + 2 + "px";
}

// ---- the update of the plan: it changes only what differs, so a field stays as it is ----

const own=(n)=>n.nodeType === 1 && n.classList.contains("talk");
const sign=(n)=>n.nodeType === 1 ? n.sig : "#" + n.data;
const addressed=(x)=>[...x.querySelectorAll("[data-at]")];
// The signature leaves out the addresses, because 1 new block changes those of all later blocks.
function signAll(root) {
	const all=addressed(root).map((x)=>[x, data(x, "at")]);
	all.forEach(([x])=>x.removeAttribute("data-at"));
	root.querySelectorAll("*").forEach((x)=>{ if (!x.ownerSVGElement) x.sig = x.outerHTML; });
	all.forEach(([x, at])=>x.setAttribute("data-at", at));
}
// Gives an equal node and the nodes in it their new addresses.
function address(a, b) {
	if (a.nodeType !== 1) return;
	const to=[b, ...addressed(b)];
	[a, ...addressed(a)].forEach((x, i)=>{ if (to[i].hasAttribute("data-at")) x.setAttribute("data-at", data(to[i], "at")); });
}
// The pairs of equal nodes: the longest common row of both lists.
function pairs(a, b) {
	const w=b.length + 1;
	const best=new Uint32Array((a.length + 1) * w);
	for (let i=a.length - 1; i >= 0; i--) for (let k=b.length - 1; k >= 0; k--) {
		best[i * w + k] = sign(a[i]) === sign(b[k]) ? best[(i + 1) * w + k + 1] + 1 : Math.max(best[(i + 1) * w + k], best[i * w + k + 1]);
	}
	const out=[];
	for (let i=0, k=0; i < a.length && k < b.length;) {
		if (sign(a[i]) === sign(b[k])) out.push([i++, k++]);
		else if (best[(i + 1) * w + k] >= best[i * w + k + 1]) i++;
		else k++;
	}
	out.push([a.length, b.length]);
	return out;
}
// The share of the words of `a` that `b` has. A block with less than half of them is another block.
const words=(x)=>x.words ||= new Set(x.sig.replace(/<[^>]*>/g, " ").split(/\s+/).filter(Boolean));
function like(a, b) {
	if (a.nodeType !== 1 || a.tagName !== b.tagName || a.tagName === "svg") return 0;
	// The first messages say which discussion it is.
	if (a.tagName === "DETAILS") {
		const [x, y]=[a, b].map((d)=>[...d.querySelectorAll("div")].map((m)=>m.textContent));
		return x.concat(0).findIndex((m, i)=>m !== y[i]);
	}
	const all=[...words(a)];
	const share=all.filter((w)=>words(b).has(w)).length / (all.length || 1);
	return a.hasAttribute("data-q") ? share >= .5 && share : share + .01;
}
// The old element that became `now[0]`, if it is not more like a later one.
function origin(old, now) {
	const best=old.reduce((x, y)=>like(y, now[0]) > (x ? like(x, now[0]) : 0) ? y : x, null);
	return best && now.every((n)=>like(best, n) <= like(best, now[0])) ? best : null;
}
function merge(a, b) {
	for (const { name } of [...a.attributes]) if (name !== "open" && !b.hasAttribute(name)) a.removeAttribute(name);
	// The user opens and closes a discussion, not the update.
	for (const { name, value } of [...b.attributes]) if (name !== "open") a.setAttribute(name, value);
	a.sig = b.sig;
	a.words = null;
	patch(a, b);
}
function patch(a, b) {
	const old=[...a.childNodes].filter((n)=>!own(n));
	const now=[...b.childNodes];
	const last=a.tagName === "DETAILS" ? [...a.childNodes].find(own) || null : null;
	let i=0, k=0;
	for (const [i1, k1] of pairs(old, now)) {
		for (; k < k1; k++) {
			const from=origin(old.slice(i, i1), now.slice(k, k1));
			if (from) {
				for (; old[i] !== from; i++) old[i].remove();
				merge(old[i++], now[k]);
			} else a.insertBefore(now[k], old[i] || last);
		}
		for (; i < i1; i++) old[i].remove();
		if (i1 < old.length) address(old[i1], now[k1]);
		i = i1 + 1;
		k = k1 + 1;
	}
}
// The block, or the only equal one after an edit that moved it to another section.
function stays(block) {
	if (block.isConnected) return block;
	const equal=addressed(doc).filter((x)=>x.tagName === block.tagName && data(x, "q") === data(block, "q"));
	return equal.length === 1 ? equal[0] : null;
}
function update(next) {
	const t=document.createElement("template");
	t.innerHTML = next.html;
	signAll(t.content);
	patch(doc, t.content);
	clean.innerHTML = next.clean || "";
	$("preview-label").hidden = !next.clean;
	if (!next.clean) preview.checked = false;
	for (const x of talks) {
		const q=data(x.block, "q");
		const to=stays(x.block) || near(x.at);
		const same=!!to && data(to, "q") === q;
		const drawn=to === x.block || (same && to.ownerSVGElement);
		if (to) { x.block = to; x.at = data(to, "at"); }
		if (x.box.isConnected && drawn) continue;
		// The block is gone. A started text moves to another block and keeps its quote.
		if (!same && !written(x) && document.activeElement !== x.input) { x.box.remove(); talks.delete(x); continue; }
		if (!same) x.quote ||= q || "";
		x.fixed &&= same;
		if (x.fixed || !to) (to || doc).appendChild(x.box); else place(x.box, to);
		about(x);
	}
	for (const m of outbox) {
		m.block = stays(m.block) || m.block;
		if (m.block.isConnected) m.at = data(m.block, "at");
	}
}
// Runs a change of the page. The focus and the selection stay, and so does the place on the
// screen of the focused field, or else of the first visible block.
function steady(change) {
	const active=document.activeElement;
	const range=active?.t && [active.selectionStart, active.selectionEnd];
	const seen=[active?.t && active, ...addressed(doc)].filter(Boolean).map((x)=>[x, x.getBoundingClientRect()])
		.filter(([, r])=>r.bottom > 45 && r.top < window.innerHeight);
	change();
	if (range && active.isConnected && document.activeElement === document.body) {
		active.focus({ preventScroll: true });
		active.setSelectionRange(...range);
	}
	const keep=seen.find(([x])=>x.isConnected);
	const by=keep ? keep[0].getBoundingClientRect().top - keep[1].top : 0;
	// With a page zoom even a scroll by 0 rounds the position, so the page would creep.
	if (Math.abs(by) >= 1) window.scrollBy(0, by);
}

// ---- the fields and the messages ----

// The block of an address, or the nearest one that stays.
const near=(at)=>find(at) || find(at.slice(0, Math.max(0, at.lastIndexOf("/")))) || doc.querySelector("[data-at]");
function talk(block) {
	block = twins(block)[0];
	for (const t of talks) if (t.block === block) return t;
	const fixed=block.tagName === "DETAILS";
	const t={ block, fixed, at: data(block, "at"), quote: "", open: fixed, shown: "", box: el("div", "talk"), head: el("b", "about"), list: el("div", "said"), input: el("textarea", "") };
	t.input.rows = 1;
	t.input.setAttribute("aria-label", "Message");
	t.box.append(t.head, t.list, t.input);
	if (fixed) block.appendChild(t.box); else place(t.box, block);
	t.input.t = t;
	talks.add(t);
	about(t);
	return t;
}
// A field below a table or a diagram, or for selected text, names what it is about.
function about(t) {
	const q=t.quote || data(t.block, "q") || "";
	const far=t.quote || t.block.ownerSVGElement || t.block.tagName === "TR";
	t.head.textContent = far && !t.fixed ? "“" + q + "”" : "";
	t.input.placeholder = t.fixed ? "Write a reply…" : "Write a message…";
}
function open(block, quote) {
	const t=talk(block);
	tell("");
	for (const x of talks) if (x !== t && !written(x)) x.open = x.fixed;
	if (quote !== undefined || !written(t)) t.quote = quote || "";
	t.open = true;
	if (t.fixed) t.block.open = true;
	about(t);
	draw();
	t.input.focus();
}
function commit(t) {
	const note=written(t);
	if (!note) return;
	const quote=t.quote || data(t.block, "q") || undefined;
	// The server takes 1 MiB.
	if (JSON.stringify([note, quote]).length > 3e5) { tell("This message or its quote is too long."); return; }
	tell("");
	const m={ id: Date.now().toString(36) + Math.random().toString(36).slice(2), at: t.at, quote, note, block: t.block };
	outbox.push(m);
	t.input.value = "";
	t.quote = "";
	grow(t.input);
	about(t);
	draw();
	t.input.scrollIntoView({ block: "nearest" });
	sending = sending.then(()=>send(m));
}
let sending=Promise.resolve();
async function send(m) {
	while (!over) {
		try {
			const r=await fetch("note", { method: "POST", body: JSON.stringify({ ...m, block: undefined, version: state.version }) });
			if (r.ok) { m.rev = await r.json(); return; }
			// The plan changed: its next version gives the block a new address.
			if (r.status === 409) { await sleep(100); continue; }
			if (r.status === 410) return refused();
		} catch (e) { /* again below */ }
		tell(LOST);
		await sleep(1000);
	}
}
function draw() {
	doc.querySelectorAll("details[data-at]").forEach((x)=>talk(x));
	const said=new Map();
	for (const m of [...state.messages, ...outbox]) {
		const block=near(m.at);
		if (!block) continue;
		const t=talk(block);
		said.set(t, [...(said.get(t) || []), m]);
	}
	for (const t of talks) {
		const list=said.get(t) || [];
		const key=JSON.stringify(list.map((m)=>[m.id, m.stage]));
		if (key !== t.shown) {
			t.shown = key;
			t.list.textContent = "";
			for (const m of list) {
				const row=el("div", m.stage === "missed" ? "msg missed" : "msg", "💬 ");
				if (!t.fixed && m.quote && m.quote !== data(t.block, "q")) row.appendChild(el("q", "", m.quote));
				row.appendChild(el("p", "", m.note));
				row.appendChild(el("i", "", STAGE[m.stage] || "Sending"));
				t.list.appendChild(row);
			}
		}
		const active=document.activeElement === t.input;
		if (!t.fixed && !list.length && !written(t) && !(active && composing)) {
			// The plan has the message now: the user goes on in the field of its discussion.
			const next=t.box.nextElementSibling;
			const to=t.answered && next?.tagName === "DETAILS" ? talk(next) : null;
			if (to || !t.open) {
				if (to && active) { next.open = true; to.input.focus({ preventScroll: true }); }
				t.box.remove();
				talks.delete(t);
			}
		}
		t.answered = list.length > 0;
	}
	const noted=new Set([...said.keys()].filter((t)=>!t.fixed).map((t)=>t.block));
	doc.querySelectorAll("[data-at]").forEach((x)=>{
		if (noted.has(x) || x.classList.contains("noted")) mark(x, noted.has(x));
	});
	approve.setAttribute("aria-disabled", !state.ready || outbox.length > 0);
	const [text, title]=AGENT[state.agent] || ["", ""];
	$("agent").textContent = text;
	$("agent").title = title;
	$("agent").className = state.agent || "";
}
function show(next) {
	steady(()=>{
		if (next.html !== undefined) update(next);
		state = next;
		outbox = outbox.filter((m)=>!(m.rev <= next.rev) && !next.messages.some((x)=>x.id === m.id));
		draw();
	});
	// Another page or the server ended the review. A message on its way still has its chance.
	if (next.end && !outbox.length) finish(next.end === "approved" ? "Approved." : "The review is over.");
}
async function follow() {
	while (!over) {
		try {
			const r=await fetch("state/" + state.rev + "/" + state.version);
			if (r.status === 410) return refused();
			if (!r.ok) throw r.status;
			const next=await r.json();
			if (say.textContent === LOST) tell("");
			show(next);
		} catch (e) {
			if (over) return;
			tell(LOST);
			await sleep(1000);
		}
	}
}

// ---- the end ----

function finish(text) {
	if (over) return;
	over = true;
	tell(text + " You can close this page.");
	document.body.inert = true;
}
// The review is over, and the server takes nothing more from this page.
function refused() {
	const lost=outbox.filter((m)=>!m.rev);
	lost.forEach((m)=>{ m.stage = "unsent"; });
	draw();
	finish(lost.length ? "The review is over. Your last message is not sent." : "The review is over.");
}
async function accept() {
	const t=unsent();
	if (t) {
		preview.checked = false;
		if (t.fixed) t.block.open = true;
		t.input.focus();
		tell("This message is not sent. Send it with Enter or delete it, then approve.");
		return;
	}
	if (outbox.length) { tell("Your last message is still on its way. Try again."); return; }
	try {
		const r=await fetch("approve", { method: "POST", body: String(state.version) });
		if (r.ok) finish("Approved."); else tell(await r.text());
	} catch (e) { tell(LOST); }
}
function escape() {
	const t=document.activeElement?.t;
	if (preview.checked) preview.checked = false;
	else if (t) {
		t.input.blur();
		if (t.fixed) return;
		t.input.value = "";
		t.open = false;
		draw();
	} else if (confirming || !(unsent() || outbox.length || state.messages.some((m)=>m.stage === "sent"))) {
		fetch("close", { method: "POST" }).then(()=>finish("Closed."), ()=>tell(LOST));
	} else {
		tell(unsent() ? "A message is not sent. Press Escape again to close without it." : "The agent does not have your last message. Press Escape again to close.");
		confirming = true;
	}
}

watch(open);
on(doc, "compositionstart", ()=>{ composing = true; });
on(doc, "compositionend", ()=>{ composing = false; });
on(doc, "input", (e)=>{ if (e.target.t) { grow(e.target); if (!say.hidden && say.textContent !== LOST) tell(""); } });
["focusin", "focusout"].forEach((type)=>on(doc, type, (e)=>{
	const t=e.target.t;
	if (t && !t.fixed) twins(t.block).forEach((x)=>x.classList.toggle("card-here", type === "focusin"));
}));
on(approve, "click", accept);
on(document, "keydown", (e)=>{
	// An input method uses Enter and Escape for its own text. WebKit ends the text before the key.
	if (e.isComposing || e.keyCode === 229) return;
	const x=e.target;
	if (e.key === "Escape") {
		e.preventDefault();
		escape();
	} else if (e.key === "Enter" && (e.metaKey || e.ctrlKey)) {
		e.preventDefault();
		accept();
	} else if (e.key === "Enter" && !e.shiftKey && x.t) {
		e.preventDefault();
		commit(x.t);
	} else if (e.key === "Enter" && x.hasAttribute?.("data-at")) {
		e.preventDefault();
		open(x);
	}
});
follow();
})();
