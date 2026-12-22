(function () {
  "use strict";
  const send = document.getElementById("send");
  const note = document.getElementById("note");
  // Each question has its own input name: q1, q2 and so on.
  const inputs = Array.from(document.querySelectorAll("input"));
  const names = Array.from(new Set(inputs.map(function (i) { return i.name; })));
  const several = names.length > 1;
  let sent = false;

  function checked(name) {
    return inputs.filter(function (i) { return i.name === name && i.checked; }).map(function (i) { return i.value; });
  }

  function update() {
    const done = names.filter(function (name) { return checked(name).length > 0; }).length;
    send.disabled = done === 0 && note.value.trim() === "";
    if (several) { send.textContent = "Send (" + done + " of " + names.length + " answered)"; }
  }

  // `extra` holds the fields of the value before the answer, for example the end of the time.
  function post(extra) {
    if (sent) { return; }
    sent = true;
    const a = extra;
    names.forEach(function (name) { a[name] = checked(name); });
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

  // With several questions a selection starts the countdown again, as typing does.
  function selected() {
    update();
    if (several) { change(); }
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
      // A click that clears the card fires no change event.
      if (i.type === "radio" && wasChecked) { i.checked = false; selected(); }
      wasChecked = false;
      update();
    });
    i.addEventListener("change", selected);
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
    inputs.forEach(function (i) { i.checked = kept[i.name].indexOf(i.value) >= 0; });
    note.value = kept.note || "";
  } catch (e) { /* nothing kept */ }
  update();
  nitpick.watchSize();
})();
