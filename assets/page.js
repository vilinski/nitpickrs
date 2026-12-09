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

  inputs.forEach(function (i) { i.addEventListener("change", update); });
  note.addEventListener("input", update);
  send.addEventListener("click", submit);
  document.addEventListener("keydown", function (e) {
    if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) {
      e.preventDefault();
      submit();
    }
  });
  if (!host) { err.textContent = "No terminal host found (window.agterm or window.ngterm)."; }
  update();
})();
