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

  return { FIT_WAIT_MS, sleep, ownSession, zoomOf, bodyHeight, waitForFit };
})("__SESSION_ID__");
