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

  function submit() {
    if (send.disabled) { return; }
    if (!host) {
      err.textContent = "No terminal host found (window.agterm or window.ngterm). Cannot send the answer.";
      return;
    }
    const a = { q1: checked() };
    const n = note.value.trim();
    if (n !== "") { a.note = n; }
    // Page bridge: agterm.request(cmd, {target, args}). The target is the page's own session.
    // The ngterm form of this call is unverified.
    const r = host.request("session.overlay.submit", { args: { value: JSON.stringify(a) } });
    if (r && typeof r.catch === "function") {
      r.catch(function (e) { err.textContent = "Send failed: " + e; });
    }
  }

  // Escape: ask the terminal to close the page's own overlay. The outcome is "dismissed".
  // Page bridge: agterm.request(cmd, {target, args}). The target is the page's own session.
  // The ngterm form of this call is unverified.
  function dismiss() {
    if (!host) {
      err.textContent = "No terminal host found (window.agterm or window.ngterm). Cannot close the page.";
      return;
    }
    try {
      const r = host.request("session.overlay.close", { args: {} });
      if (r && typeof r.catch === "function") {
        r.catch(function (e) { err.textContent = "Close failed: " + e; });
      }
    } catch (e) {
      err.textContent = "Close failed: " + e;
    }
  }

  let lastHeight = -1;

  // Fit the floating panel to the content: session.overlay.resize with the page height in points.
  // The target is the page's own session. A failed resize is ignored: the panel keeps its percent size.
  // The ngterm form of this call is unverified.
  function fit() {
    if (!host) { return; }
    const h = Math.ceil(document.body.getBoundingClientRect().height);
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
})();
