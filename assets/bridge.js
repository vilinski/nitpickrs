// The bridge to the terminal, the panel fit and the theme menu. The script is in the head,
// so the stored theme applies before the first paint.
const nitpick = (() => {
	"use strict";
	const host = window.agterm || window.ngterm;
	const NO_HOST = "No terminal host found (window.agterm or window.ngterm).";
	const show = (text) => {
		const err = document.getElementById("err");
		if (err) { err.textContent = text; }
	};

	// A failed request shows its text in the error line, then calls onFail (optional).
	function call(cmd, args, action, failed, onFail) {
		const fail = (text) => {
			show(text);
			if (onFail) { onFail(); }
		};
		if (!host) { fail(NO_HOST + " Cannot " + action + "."); return; }
		try {
			const r = host.request(cmd, { args: args });
			if (r && r.catch) { r.catch((e) => fail(failed + e)); }
		} catch (e) {
			fail(failed + e);
		}
	}

	const dismiss = () => call("session.overlay.close", {}, "close the page", "Close failed: ");

	function overlays(node, out) {
		if (node && typeof node === "object") {
			for (const k of Object.keys(node)) {
				if (k === "htmlOverlays" && Array.isArray(node[k])) { out.push(...node[k]); }
				overlays(node[k], out);
			}
		}
		return out;
	}

	// agterm has 1 page zoom for all HTML overlays, so the first usable zoom is the own zoom.
	const zoomOf = (tree) => {
		const o = overlays(tree, []).find((o) => o && typeof o.zoom === "number" && isFinite(o.zoom) && o.zoom > 0);
		return o ? o.zoom : 1;
	};

	// The panel height is the body height times the zoom. An older run must not overwrite a newer one.
	let lastHeight = -1;
	let run = 0;
	function fit() {
		if (!host) { return; }
		const mine = ++run;
		const apply = (zoom) => {
			const h = Math.ceil(document.body.getBoundingClientRect().height * zoom);
			if (mine !== run || h === lastHeight) { return; }
			lastHeight = h;
			try {
				const r = host.request("session.overlay.resize", { args: { height: h } });
				if (r && r.catch) { r.catch(() => {}); }
			} catch (e) { /* the panel keeps its size */ }
		};
		try {
			Promise.resolve(host.request("tree")).then(zoomOf).then(apply, () => apply(1));
		} catch (e) {
			apply(1);
		}
	}

	// A zoom changes the window, not the body.
	function watchSize() {
		if (!host) { show(NO_HOST); return; }
		fit();
		if (window.ResizeObserver) { new ResizeObserver(fit).observe(document.body); }
		window.addEventListener("resize", fit);
	}

	// data-theme of <html> is "light", "dark" or missing (System).
	const KEY = "nitpickrs.theme";
	let theme = "";
	function setTheme(v) {
		const root = document.documentElement;
		theme = v === "light" || v === "dark" ? v : "";
		if (theme) { root.setAttribute("data-theme", theme); } else { root.removeAttribute("data-theme"); }
	}
	try { setTheme(localStorage.getItem(KEY)); } catch (e) { /* no storage */ }

	function menu() {
		const make = (tag, attrs, parent) => {
			const x = parent.appendChild(document.createElement(tag));
			for (const k in attrs) { x.setAttribute(k, attrs[k]); }
			return x;
		};
		const slot = document.getElementById("theme") || make("div", { id: "theme" }, document.body);
		const gear = make("button", { type: "button", title: "Theme", "aria-label": "Theme", "aria-haspopup": "menu" }, slot);
		gear.innerHTML = '<svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="12" cy="12" r="8.5" stroke-width="3" stroke-dasharray="3.34"/><circle cx="12" cy="12" r="5" stroke-width="2"/></svg>';
		const list = make("div", { role: "menu", "aria-label": "Theme" }, slot);
		// The top bar is sticky, so a plain focus() would scroll the page to the top.
		const go = (b) => b.focus({ preventScroll: true });
		const open = (on) => {
			list.hidden = !on;
			gear.setAttribute("aria-expanded", on);
		};
		const items = ["System", "Light", "Dark"].map((name) => {
			const b = make("button", { type: "button", role: "menuitemradio" }, list);
			b.textContent = name;
			b.v = name === "System" ? "" : name.toLowerCase();
			b.addEventListener("click", () => {
				setTheme(b.v);
				try { localStorage.setItem(KEY, theme); } catch (e) { /* no storage */ }
				open(false);
				go(gear);
			});
			return b;
		});
		open(false);
		gear.addEventListener("click", () => {
			open(list.hidden);
			items.forEach((b) => b.setAttribute("aria-checked", b.v === theme));
			if (!list.hidden) { go(items.find((b) => b.v === theme)); }
		});
		list.addEventListener("keydown", (e) => {
			const step = { ArrowDown: 1, ArrowUp: 2 }[e.key];
			if (step) {
				e.preventDefault();
				go(items[(items.indexOf(document.activeElement) + step) % 3]);
			}
		});
		// The window sees each click and key first, so an open menu takes the first Escape.
		window.addEventListener("click", (e) => {
			if (!e.target.closest("#theme")) { open(false); }
		}, true);
		window.addEventListener("keydown", (e) => {
			if (e.key === "Escape" && !list.hidden) {
				e.preventDefault();
				e.stopImmediatePropagation();
				open(false);
				go(gear);
			}
		}, true);
	}
	if (document.readyState === "loading") { document.addEventListener("DOMContentLoaded", menu); } else { menu(); }

	return { host: host, call: call, dismiss: dismiss, watchSize: watchSize };
})();
