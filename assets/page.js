(function () {
  "use strict";
  const host = window.agterm || window.ngterm;
  const send = document.getElementById("send");
  const note = document.getElementById("note");
  const err = document.getElementById("err");
  const inputs = Array.from(document.querySelectorAll('input[name="q1"]'));

  function checked() {
    return inputs.filter(function (i) { return i.checked; }).map(function (i) { return i.value; });
  }

  function update() {
    send.disabled = checked().length === 0 && note.value.trim() === "";
  }

  // Page bridge: agterm.request(cmd, {target, args}). The target is the page's own session.
  // The ngterm form of this call is unverified.
  // A failed request, rejected or thrown, shows its text in the error line.
  function call(cmd, args, action, failed) {
    if (!host) {
      err.textContent = "No terminal host found (window.agterm or window.ngterm). Cannot " + action + ".";
      return;
    }
    try {
      const r = host.request(cmd, { args: args });
      if (r && typeof r.catch === "function") {
        r.catch(function (e) { err.textContent = failed + e; });
      }
    } catch (e) {
      err.textContent = failed + e;
    }
  }

  function submit() {
    if (send.disabled) { return; }
    const a = { q1: checked() };
    const n = note.value.trim();
    if (n !== "") { a.note = n; }
    call("session.overlay.submit", { value: JSON.stringify(a) }, "send the answer", "Send failed: ");
  }

  // Escape: ask the terminal to close the page's own overlay. The outcome is "dismissed".
  function dismiss() {
    call("session.overlay.close", {}, "close the page", "Close failed: ");
  }

  let lastHeight = -1;
  let run = 0;

  // Collect the entries of every "htmlOverlays" array, at any depth of the tree reply.
  function overlays(node, out) {
    if (node && typeof node === "object") {
      Object.keys(node).forEach(function (k) {
        if (k === "htmlOverlays" && Array.isArray(node[k])) {
          node[k].forEach(function (o) { out.push(o); });
        }
        overlays(node[k], out);
      });
    }
    return out;
  }

  // The page zoom. agterm has one page zoom for every HTML overlay of the app, so the zoom of
  // the first htmlOverlays entry with a finite number above 0 is the zoom of this page too.
  // The own entry is not looked up: the page has no URL (location.href is about:blank), the
  // bridge exposes no page id, and a title match fails when two pages have one title.
  // 1 when no entry has a usable zoom.
  function zoomOf(tree) {
    const found = overlays(tree, []).find(function (o) {
      return !!o && typeof o.zoom === "number" && isFinite(o.zoom) && o.zoom > 0;
    });
    return found ? found.zoom : 1;
  }

  // Fit the floating panel to the content: session.overlay.resize with the height in points.
  // The height in CSS pixels is multiplied by the page zoom, which is read again on every run.
  // The target is the page's own session. A failed resize is ignored: the panel keeps its size.
  // The ngterm form of these calls is unverified.
  function fit() {
    if (!host) { return; }
    const mine = ++run;
    function apply(zoom) {
      // An older run must not overwrite the zoom of a newer one.
      if (mine !== run) { return; }
      const h = Math.ceil(document.body.getBoundingClientRect().height * zoom);
      if (h === lastHeight) { return; }
      lastHeight = h;
      try {
        const r = host.request("session.overlay.resize", { args: { height: h } });
        if (r && typeof r.catch === "function") {
          r.catch(function () {});
        }
      } catch (e) {
        // ignored on purpose
      }
    }
    let t;
    try {
      t = host.request("tree");
    } catch (e) {
      apply(1);
      return;
    }
    Promise.resolve(t).then(function (tree) {
      let z = 1;
      try { z = zoomOf(tree); } catch (e) { z = 1; }
      apply(z);
    }, function () { apply(1); });
  }

  inputs.forEach(function (i) {
    // A radio fires no change event when the checked one is clicked again.
    // A mouse click on the selected card clears it. Only pointerdown arms this,
    // so the keyboard keeps normal radio behaviour.
    let wasChecked = false;
    const card = i.closest("label");
    if (card) {
      card.addEventListener("pointerdown", function () { wasChecked = i.checked; });
    }
    i.addEventListener("click", function () {
      if (i.type === "radio" && wasChecked) { i.checked = false; }
      wasChecked = false;
      update();
    });
    i.addEventListener("change", update);
  });
  note.addEventListener("input", update);
  send.addEventListener("click", submit);
  document.addEventListener("keydown", function (e) {
    if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) {
      e.preventDefault();
      submit();
    } else if (e.key === "Escape") {
      // While an input method composes text, Escape only cancels the composition.
      if (e.isComposing) { return; }
      e.preventDefault();
      dismiss();
    }
  });
  if (!host) { err.textContent = "No terminal host found (window.agterm or window.ngterm)."; }
  update();
  fit();
  if (window.ResizeObserver) { new ResizeObserver(fit).observe(document.body); }
  // A zoom change can change the viewport without a change of the body height in CSS pixels.
  window.addEventListener("resize", fit);
})();
