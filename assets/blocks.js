const blocks=(()=>{
"use strict";
// The blocks of a plan: their marks, the place of a field and the pick by mouse.
const { $, on } = nitpick;
const data=(x, name)=>x.getAttribute("data-" + name);
const twins=(b)=>b.ownerSVGElement ? [...b.ownerSVGElement.querySelectorAll("[data-at]")].filter((x)=>data(x, "at") === data(b, "at")) : [b];
function mark(block, on) {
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
function place(box, block) {
	if (block.tagName === "LI") {
		block.insertBefore(box, block.querySelector(":scope > ul, :scope > ol"));
		return;
	}
	const b=block.closest(".table-wrap, .diagram-block") || block;
	b.parentNode.insertBefore(box, b.nextSibling);
}
function pick(target, open) {
	const sel=window.getSelection?.();
	const text=sel && !sel.isCollapsed && sel.rangeCount > 0 ? sel.toString().replace(/\s+/g, " ").trim() : "";
	if (text !== "") {
		const node=sel.getRangeAt(0).startContainer;
		const el=node.nodeType === 1 ? node : node.parentElement;
		if (!el || el.closest(".talk, details")) return;
		const block=el.closest("[data-at]");
		if (!el.closest("svg")) {
			if (block) open(block, text);
			return;
		}
	}
	const block=target.closest("[data-at]");
	if (block) open(twins(block)[0]);
}
// `open` gets the block, and the text when the user selected some.
function watch(open) {
	const doc=$("doc");
	let hovered=[];
	on(document, "mouseover", (e)=>{
		const b=(e.target.it || e.target).closest?.("[data-at]");
		hovered.forEach((x)=>x.classList.remove("hov"));
		hovered = b?.ownerSVGElement ? twins(b) : [];
		hovered.forEach((x)=>x.classList.add("hov"));
	});
	on(doc, "mouseup", (e)=>{
		const target=e.target.it || e.target;
		if (!target.closest || target.closest(".talk, details, a, .block-marker")) return;
		setTimeout(()=>pick(target, open));
	});
	on(doc, "click", (e)=>{
		const to=e.target.closest?.(".block-marker")?.closest("section").querySelector('[tabindex="0"]');
		if (to) open(to);
	});
}
return { data, twins, mark, place, watch };
})();
