```toml
key = "logic-agterm-no-localstorage"
kind = "logic"
state = "active"
version = "v-fa1b5154c2678974"
seq = 2
author = "worker:work"
human = false
adr = false
title = "agterm file pages have no localStorage"
short = "localStorage throws SecurityError in the agterm overlay; the theme choice does not persist"
at = 2026-12-17T11:27:47Z
```

In the agterm overlay, each access to localStorage of a nitpickrs file page throws SecurityError: The operation is insecure (live test of themeswitch#01, 2026-12-17). Wrap each access in try/catch. A choice that must stay for the next page needs another channel, for example a file through the host.
