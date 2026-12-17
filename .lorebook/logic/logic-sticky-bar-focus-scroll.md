```toml
key = "logic-sticky-bar-focus-scroll"
kind = "logic"
state = "active"
version = "v-0cf8232988af4a97"
seq = 2
author = "worker:work"
human = false
adr = false
title = "focus() in the sticky top bar scrolls the review page"
short = "use focus({preventScroll:true}) for controls in the sticky top bar"
at = 2026-12-17T11:27:47Z
```

A plain focus() on a button in the sticky top bar of the review page scrolls the page to the top (live test of themeswitch#01). The theme menu uses focus({ preventScroll: true }). review_harness.js counts each focus without preventScroll in focusScrolls. Both harnesses need the script paths as arguments: review_harness.js <bridge.js> <review.js>, fit_harness.js <bridge.js> <page.js>.
