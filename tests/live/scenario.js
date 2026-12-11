// Scenario for the live test of the `ask` page. The harness replaces the two placeholders and
// the wrapper of `agtermctl` appends the result to the page file, after `</html>`.
// It runs inside the real page, in the web view of a real agterm session.
// setTimeout is used on purpose: a hidden web view may not draw frames (no requestAnimationFrame)
// and may not fire a ResizeObserver.
(function () {
  "use strict";
  const SESSION_ID = "__SESSION_ID__";
  // "answer": report, then send. "second-card": click the second card first. "escape": press Escape.
  const MODE = "__MODE__";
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

  // Wait until the panel fits the content, at most FIT_WAIT_MS. Returns the last tree entry.
  async function waitForFit() {
    const end = Date.now() + FIT_WAIT_MS;
    let s = await ownSession();
    while (!fits(s) && Date.now() < end) {
      await sleep(100);
      s = await ownSession();
    }
    return s;
  }

  function report(s) {
    const send = document.getElementById("send").getBoundingClientRect();
    return {
      zoom: zoomOf(s),
      bodyHeight: bodyHeight(),
      overlayWidth: s.overlayWidth,
      overlayHeight: s.overlayHeight,
      innerHeight: window.innerHeight,
      sendTop: send.top,
      sendBottom: send.bottom,
    };
  }

  // The note is free text, so it carries the report to stdout of `nitpickrs ask`.
  function sendWithNote(text) {
    const note = document.getElementById("note");
    note.value = text;
    note.dispatchEvent(new Event("input", { bubbles: true }));
    document.getElementById("send").click();
  }

  async function run() {
    if (MODE === "escape") {
      // Wait for the page to be loaded, so that Escape reaches a finished page.
      await waitForFit();
      document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
      return;
    }
    const s = await waitForFit();
    if (MODE === "second-card") {
      document.querySelectorAll('input[name="q1"]')[1].click();
    }
    sendWithNote(JSON.stringify(report(s)));
  }

  run().catch(function (e) {
    sendWithNote("scenario error: " + e);
  });
})();
