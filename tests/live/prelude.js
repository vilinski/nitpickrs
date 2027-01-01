// Helpers that both scenario scripts share. The harness replaces the placeholder and puts this
// file in front of the scenario, in the same script element.
// setTimeout is used on purpose: a hidden web view may not draw frames (no requestAnimationFrame)
// and may not fire a ResizeObserver.
const npLive = (function (SESSION_ID) {
  "use strict";
  const FIT_WAIT_MS = 8000;

  function sleep(ms) {
    return new Promise(function (resolve) { setTimeout(resolve, ms); });
  }

  // The object with this id, at any depth of the tree reply.
  function findSession(node) {
    if (!node || typeof node !== "object") { return null; }
    if (node.id === SESSION_ID && !Array.isArray(node)) { return node; }
    const keys = Object.keys(node);
    for (let i = 0; i < keys.length; i += 1) {
      const hit = findSession(node[keys[i]]);
      if (hit) { return hit; }
    }
    return null;
  }

  async function ownSession() {
    const s = findSession(await window.agterm.request("tree"));
    if (!s) { throw new Error("session " + SESSION_ID + " not in the tree reply"); }
    return s;
  }

  function zoomOf(s) {
    const o = Array.isArray(s.htmlOverlays) ? s.htmlOverlays[0] : null;
    return o && typeof o.zoom === "number" && o.zoom > 0 ? o.zoom : 1;
  }

  function bodyHeight() {
    return document.body.getBoundingClientRect().height;
  }

  function fits(s) {
    return typeof s.overlayHeight === "number"
      && Math.abs(s.overlayHeight - bodyHeight() * zoomOf(s)) <= 2;
  }

  // Wait until the panel height equals body height x zoom, at most FIT_WAIT_MS.
  // Returns the last tree entry.
  async function waitForFit() {
    const end = Date.now() + FIT_WAIT_MS;
    let s = await ownSession();
    while (!fits(s) && Date.now() < end) {
      await sleep(100);
      s = await ownSession();
    }
    return s;
  }

  // ---- The theme menu of both pages (themeswitch#01) ----

  const THEME_KEY = "nitpickrs.theme";

  function stored() {
    try { return localStorage.getItem(THEME_KEY); } catch (e) { return "error: " + e; }
  }

  function colorsOf(el) {
    if (!el) { return null; }
    const c = getComputedStyle(el);
    return { color: c.color, background: c.backgroundColor, fill: c.fill, stroke: c.stroke };
  }

  // The computed colors of the body and of each probe. A probe is a function that finds 1 element.
  function look(probes) {
    const out = {
      body: colorsOf(document.body),
      main: colorsOf(document.querySelector("main")),
      send: colorsOf(document.getElementById("send") || document.getElementById("approve")),
    };
    Object.keys(probes).forEach(function (k) { out[k] = colorsOf(probes[k]()); });
    return out;
  }

  function systemDark() { return matchMedia("(prefers-color-scheme: dark)").matches; }

  // Clicks the gear and then Light, Dark, System and the item `last`, as a person does.
  // After each choice it records the theme attribute, the stored value and the colors.
  async function themeRun(probes, last) {
    const root = document.documentElement;
    const gear = document.querySelector("#theme > button");
    const menu = document.querySelector('#theme [role="menu"]');
    if (!gear || !menu) { throw new Error("no theme menu"); }
    const rep = {
      stored: stored(),
      start: root.getAttribute("data-theme"),
      systemDark: systemDark(),
      closedAtStart: menu.hidden,
      look: { start: look(probes) },
      steps: [],
    };
    for (const name of ["Light", "Dark", "System", last]) {
      gear.click();
      const opened = !menu.hidden && gear.getAttribute("aria-expanded") === "true";
      const items = Array.from(menu.querySelectorAll('[role="menuitemradio"]'));
      const checked = items.filter(function (b) { return b.getAttribute("aria-checked") === "true"; })
        .map(function (b) { return b.textContent; });
      const item = items.find(function (b) { return b.textContent === name; });
      if (!item) { throw new Error("no menu item " + name); }
      item.click();
      await sleep(100);
      rep.steps.push({
        name: name,
        opened: opened,
        checkedOnOpen: checked,
        closed: menu.hidden,
        theme: root.getAttribute("data-theme"),
        stored: stored(),
      });
      rep.look[name] = look(probes);
    }
    return rep;
  }

  // The start state of a second run. Then it sets the stored value back to `original`
  // ("-" for no value), because a file page may share its storage with the pages of the owner.
  function themeStored(probes, original) {
    const rep = {
      stored: stored(),
      start: document.documentElement.getAttribute("data-theme"),
      systemDark: systemDark(),
      look: look(probes),
    };
    try {
      if (original === "-") { localStorage.removeItem(THEME_KEY); } else { localStorage.setItem(THEME_KEY, original); }
      rep.restored = stored();
    } catch (e) {
      rep.restored = "error: " + e;
    }
    return rep;
  }

  return { FIT_WAIT_MS, sleep, ownSession, zoomOf, bodyHeight, waitForFit, themeRun, themeStored };
})("__SESSION_ID__");
