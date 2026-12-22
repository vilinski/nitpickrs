const nitpick=(()=>{
"use strict";
// `nitpickrs --http`: no terminal, so submit and close are POSTs beside the page.
let gone=false;
const web={ request(cmd, o) {
	const to=cmd.split(".")[2];
	if (gone || (to !== "submit" && to !== "close")) return Promise.resolve();
	gone = true;
	return fetch(to, { method: "POST", body: o.args.value }).then((r)=>{
		if (!r.ok) throw "HTTP " + r.status;
		const v=JSON.parse(o.args.value || "{}");
		show((v.timeout || v.failed || v.done === false ? "The time is up." : "Done.") + " You can close this page.");
		$("err").style.color = "inherit";
		["confirm", "paused", "countdown"].forEach((id)=>{ if ($(id)) $(id).hidden = true; });
		document.body.inert = true;
	}).catch((e)=>{ gone = false; throw e; });
} };
const host=window.agterm || window.ngterm || (/^http/.test(window.location?.protocol) && web);
const NO_HOST="No terminal host found (window.agterm or window.ngterm).";
const $ = (id)=>document.getElementById(id);
const on=(x, type, f, opts)=>x.addEventListener(type, f, opts);
const show=(text)=>{ if ($("err")) $("err").textContent = text; };
// In a browser a link would replace the page and lose the notes.
if (host === web) on(document, "click", (e)=>{
	const a=e.target.closest("a[href]");
	if (a) a.target = "_blank";
});
function call(cmd, args, action, failed, onFail) {
	const fail=(text)=>{ show(text); if (onFail) onFail(); };
	if (!host) { fail(NO_HOST + " Cannot " + action + "."); return; }
	try {
		const r=host.request(cmd, { args });
		if (r && r.catch) r.catch((e)=>fail(failed + e));
	} catch (e) {
		fail(failed + e);
	}
}
const dismiss=()=>call("session.overlay.close", {}, "close the page", "Close failed: ");
let failures=0;
function submit(v, retry) {
	const cmd="session.overlay.submit";
	call(cmd, {value:JSON.stringify(v)}, v.q1 ? "send the answer" : "send the notes", "Send failed: ", ()=>{
		if ((v.timeout || v.done === false) && ++failures === 3)
			call(cmd, {value:'{"failed":true}'}, "", "", dismiss);
		else retry();
	});
}
function overlays(node, out) {
	if (node && typeof node === "object") {
		for (const k of Object.keys(node)) {
			if (k === "htmlOverlays" && Array.isArray(node[k])) out.push(...node[k]);
			overlays(node[k], out);
		}
	}
	return out;
}
const zoomOf=(tree)=>{
	const o=overlays(tree, []).find((o)=>o && typeof o.zoom === "number" && isFinite(o.zoom) && o.zoom > 0);
	return o ? o.zoom : 1;
};
let lastHeight=-1;
let run=0;
function fit() {
	if (!host) return;
	const mine=++run;
	const apply=(zoom)=>{
		const h=Math.ceil(document.body.getBoundingClientRect().height * zoom);
		if (mine !== run || h === lastHeight) return;
		lastHeight = h;
		try {
			const r=host.request("session.overlay.resize", { args: { height: h } });
			if (r && r.catch) r.catch(()=>{});
		} catch (e) { /* it keeps its size */ }
	};
	try {
		Promise.resolve(host.request("tree")).then(zoomOf).then(apply, ()=>apply(1));
	} catch (e) {
		apply(1);
	}
}
function watchSize() {
	if (!host) { show(NO_HOST); return; }
	fit();
	if (window.ResizeObserver) new ResizeObserver(fit).observe(document.body);
	on(window, "resize", fit);
}

function clock(box, end, ask) {
	const t=+(box.getAttribute("data-timeout") ?? Infinity);
	const i=+box.getAttribute("data-idle");
	const due=(t - (ask ? 0 : Math.min(10, t / 2))) * 1e3;
	const idle=i > 0 ? i * 1e3 : Infinity;
	const hard=Math.max(t, 600) * 1e3;
	const chip=$("countdown");
	const pn=()=>performance.now();
	let shift=0;
	let at=-1;
	const now=()=>(at < 0 ? pn() : at) - shift;
	const start=now();
	let last=start, act = start;
	const left=()=>Math.min(last + due, act + idle, start + hard) - now();
	const change=()=>{ if (left() > 0) last = act = now(); };
	if (!host || Math.min(due, idle) === Infinity) return change;
	"keydown input mousedown selectionchange scroll wheel".split(" ").forEach((type)=>{
		on(document, type, (e)=>{ if (at < 0 && left() > 0 && !chip.contains(e.target)) act = now(); }, { capture: true, passive: true });
	});
	const tick=()=>{
		const s=Math.max(0, Math.ceil(left() / 1e3));
		$("countdown-text").textContent = Math.floor(s / 60) + ":" + String(s % 60).padStart(2, "0") + (at < 0 ? " left" : " paused");
		if (!s && at < 0) end();
	};
	on(chip, "mousedown", (e)=>e.preventDefault());
	on(chip, "click", ()=>{
		if (left() <= 0) return tick();
		if (at < 0) at = pn(); else { shift += pn() - at; at = -1; }
		chip.classList.toggle("paused", at >= 0);
		chip.querySelector("use").setAttribute("href", at < 0 ? "#i-clock" : "#i-pause");
		$("paused").hidden = at < 0;
		tick();
	});
	chip.hidden = false;
	tick();
	setInterval(tick, 500);
	return change;
}
const KEY = "nitpickrs.theme";
let theme="";
function setTheme(v) {
	const root=document.documentElement;
	theme = v === "light" || v === "dark" ? v : "";
	theme ? root.setAttribute("data-theme", theme) : root.removeAttribute("data-theme");
}
try { setTheme(localStorage.getItem(KEY)); } catch (e) { /* no storage */ }
function menu() {
	const make=(tag, attrs, parent)=>{
		const x=parent.appendChild(document.createElement(tag));
		for (const k in attrs) x.setAttribute(k, attrs[k]);
		return x;
	};
	const slot=$("theme") || make("div", { id: "theme" }, document.body);
	const gear=make("button", { type: "button", title: "Theme", "aria-label": "Theme", "aria-haspopup": "menu" }, slot);
	gear.innerHTML = '<svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="12" cy="12" r="8.5" stroke-width="3" stroke-dasharray="3.34"/><circle cx="12" cy="12" r="5" stroke-width="2"/></svg>';
	const list=make("div", { role: "menu", "aria-label": "Theme" }, slot);
	const go=(b)=>b.focus({ preventScroll: true });
	const open=(on)=>{
		list.hidden = !on;
		gear.setAttribute("aria-expanded", on);
	};
	const items=["System", "Light", "Dark"].map((name)=>{
		const b=make("button", { type: "button", role: "menuitemradio" }, list);
		b.textContent = name;
		b.v = name === "System" ? "" : name.toLowerCase();
		on(b, "click", ()=>{
			setTheme(b.v);
			try { localStorage.setItem(KEY, theme); } catch (e) { /* no storage */ }
			open(false);
			go(gear);
		});
		return b;
	});
	open(false);
	on(gear, "click", ()=>{
		open(list.hidden);
		items.forEach((b)=>b.setAttribute("aria-checked", b.v === theme));
		if (!list.hidden) go(items.find((b)=>b.v === theme));
	});
	on(list, "keydown", (e)=>{
		const step={ ArrowDown: 1, ArrowUp: 2 }[e.key];
		if (step) {
			e.preventDefault();
			go(items[(items.indexOf(document.activeElement) + step) % 3]);
		}
	});
	on(window, "click", (e)=>{
		if (!e.target.closest("#theme")) open(false);
	}, true);
	on(window, "keydown", (e)=>{
		if (e.key === "Escape" && !list.hidden) {
			e.preventDefault();
			e.stopImmediatePropagation();
			open(false);
			go(gear);
		}
	}, true);
}
if (document.readyState === "loading") on(document, "DOMContentLoaded", menu); else menu();
return { host, $, on, submit, dismiss, watchSize, clock };
})();
