// Scenario for the live test of the `ask` page. The harness replaces the two placeholders, puts
// prelude.js (the shared helpers) in front of it and the wrapper of `agtermctl` appends the result to the page file, after `</html>`.
// It runs inside the real page, in the web view of a real agterm session.
// setTimeout is used on purpose: a hidden web view may not draw frames (no requestAnimationFrame)
// and may not fire a ResizeObserver.
(function () {
  "use strict";
  // "answer": report, then send. "second-card": click the second card first. "escape": press Escape.
  // "visuals": choose an option of 2 questions, scroll to Send, report pictures and diagrams.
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
    const chip=document.getElementById("countdown");
    const note=document.getElementById("note");
    if (MODE === "pause") {
      chip.click();
      await npLive.sleep(5000);
      if (!chip.textContent.endsWith(" paused")) throw Error("missing pause");
      chip.click();
      return;
    }
    if (MODE === "again") {
      note.value="Keep my answer";
      note.dispatchEvent(new Event("input",{bubbles:true}));
      return;
    }
    if (MODE.startsWith("picture:")) {
      const [,state,theme]=MODE.split(":");
      document.documentElement.setAttribute("data-theme",theme);
      await npLive.sleep(2300);
      if (state==="pause") chip.click();
      else {
        note.value="Looks good.";
        note.dispatchEvent(new Event("input",{bubbles:true}));
        note.focus();
      }
      await npLive.sleep(600);
      const root=document.documentElement.cloneNode(true);
      root.querySelectorAll("script").forEach(s=>s.remove());
      root.querySelector("textarea").textContent=note.value;
      const w=document.body.offsetWidth,h=document.body.offsetHeight;
      const svg='<svg xmlns="http://www.w3.org/2000/svg" width="'+w+'" height="'+h+'"><foreignObject width="100%" height="100%">'+new XMLSerializer().serializeToString(root)+'</foreignObject></svg>';
      const img=new Image();
      img.src="data:image/svg+xml;charset=utf-8,"+encodeURIComponent(svg);
      await img.decode();
      const canvas=document.createElement("canvas");
      canvas.width=w*2; canvas.height=h*2;
      canvas.getContext("2d").drawImage(img,0,0,w*2,h*2);
      sendWithNote(canvas.toDataURL());
      return;
    }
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
    if (MODE === "visuals") {
      const s = await waitForFit();
      const images = Array.from(document.images);
      const end = Date.now() + 5000;
      while (!images.every((i) => i.complete) && Date.now() < end) { await npLive.sleep(50); }
      document.querySelector('input[name="q1"][value="tabs"]').click();
      document.querySelector('input[name="q2"][value="after-apply"]').click();
      // The panel is at most 80% of the session, so Send is below its edge: scroll to the end.
      window.scrollTo(0, document.documentElement.scrollHeight);
      await npLive.sleep(300);
      const rep = report(s);
      rep.images = images.map((i) => i.naturalWidth);
      rep.diagrams = Array.from(document.querySelectorAll(".diagram-block svg")).map(function (svg) {
        const box = svg.getBoundingClientRect();
        return [box.width, box.height];
      });
      rep.sendText = document.getElementById("send").textContent;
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
