(function () {
  "use strict";
  const send = document.getElementById("send");
  const note = document.getElementById("note");
  const inputs = Array.from(document.querySelectorAll('input[name="q1"]'));
  let sent = false;

  function checked() {
    return inputs.filter(function (i) { return i.checked; }).map(function (i) { return i.value; });
  }

  function update() {
    send.disabled = checked().length === 0 && note.value.trim() === "";
  }

  // `extra` holds the fields of the value before the answer, for example the end of the time.
  function post(extra) {
    if (sent) { return; }
    sent = true;
    const a = Object.assign(extra, { q1: checked() });
    const n = note.value.trim();
    if (n !== "") { a.note = extra.timeout ? note.value : n; }
    nitpick.submit(a, ()=>{ sent = false; });
  }

  function submit() {
    if (!send.disabled) { post({}); }
  }

  // At the end of the time the page sends what it has. With a typed text the program
  // offers to go on.
  const change = nitpick.clock(document.querySelector("main"), function () { post({ timeout: true }); }, true);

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
  note.addEventListener("input", function () { update(); change(); });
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

  // The answer of the last round, when the time ended with a typed text.
  try {
    const kept = JSON.parse(document.querySelector("main").getAttribute("data-kept"));
    inputs.forEach(function (i) { i.checked = kept.q1.indexOf(i.value) >= 0; });
    note.value = kept.note || "";
  } catch (e) { /* nothing kept */ }
  update();
  nitpick.watchSize();
})();
