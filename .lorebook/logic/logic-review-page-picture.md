```toml
key = "logic-review-page-picture"
kind = "logic"
state = "active"
version = "v-6b6f537d2b1c6553"
seq = 2
author = "worker:work"
human = false
adr = false
title = "Picture of the review page without screen capture"
short = "Capture the page HTML with a fake agtermctl and render it with headless Chromium"
at = 2026-12-18T10:12:47Z
```

In a CM slot the shell has no AGTERM_SESSION_ID and screencapture fails (no screen recording permission). To get a picture of the review page: put a fake agtermctl first in PATH that copies the file after --html, run nitpickrs review on the fixture, then render the copy with the Playwright chrome-headless-shell (~/Library/Caches/ms-playwright/chromium_headless_shell-*) at width 768. The page is the same HTML; the engine is Chromium, not the WebKit of agterm.
