// Scenario for the live test of the `ask` page. The harness replaces the two placeholders, puts
// prelude.js (the shared helpers) in front of it and the wrapper of `agtermctl` appends the result to the page file, after `</html>`.
// It runs inside the real page, in the web view of a real agterm session.
// setTimeout is used on purpose: a hidden web view may not draw frames (no requestAnimationFrame)
// and may not fire a ResizeObserver.
(function () {
  "use strict";
  // "answer": report, then send. "second-card": click the second card first. "escape": press Escape.
  // "theme:<last>": use the theme menu, end with the item <last>, and send the report.
  // "themeStored:<value>": report the start theme, then set the stored value back to <value>.
  const MODE = "__MODE__";
  const { waitForFit, zoomOf, bodyHeight, themeRun, themeStored } = npLive;
  const PROBES = { card: function () { return document.querySelector(".card"); } };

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
    if (MODE.startsWith("theme:")) {
      await waitForFit();
      // A chosen card must stay chosen: the theme changes without a reload.
      const second = document.querySelectorAll('input[name="q1"]')[1];
      second.click();
      const rep = await themeRun(PROBES, MODE.slice(6));
      rep.kept = second.checked;
      sendWithNote(JSON.stringify(rep));
      return;
    }
    if (MODE.startsWith("themeStored:")) {
      const rep = themeStored(PROBES, MODE.slice(12));
      await waitForFit();
      sendWithNote(JSON.stringify(rep));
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
