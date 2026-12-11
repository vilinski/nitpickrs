(function () {
  "use strict";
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
    const a = { q1: checked() };
    const n = note.value.trim();
    if (n !== "") { a.note = n; }
    nitpick.call("session.overlay.submit", { value: JSON.stringify(a) }, "send the answer", "Send failed: ");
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
      nitpick.dismiss();
    }
  });
  if (!nitpick.host) { err.textContent = "No terminal host found (window.agterm or window.ngterm)."; }
  update();
  nitpick.watchSize();
})();
