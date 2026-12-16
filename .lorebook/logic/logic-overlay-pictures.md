```toml
key = "logic-overlay-pictures"
kind = "logic"
state = "active"
version = "v-e6c6f651a6537345"
seq = 2
author = "worker:work"
human = false
adr = false
title = "How to take a picture of an agterm overlay on this Mac"
short = "Run screencapture -l <window id> inside an agterm session, in an extra window parked off the screen"
at = 2026-12-16T20:36:01Z
```

A Run process has no screen recording permission: screencapture fails with 'could not create image from display'. agterm has the permission, so screencapture works when an agterm session runs it (agtermctl session new --command). A selected session must be on screen to render its overlay. Do not open a window in front of the person: they close it. Use agtermctl window new NAME --minimized, window move to x 3000 (macOS keeps 80 points on the screen), session new --window, window minimize off, then window select of the person's window. Find the CGWindowID with CGWindowListCopyWindowInfo (owner agterm, size of the window) and run screencapture -x -o -l<id> from a script in a session of that window. Close the sessions and delete the window at the end. Example script: mermaid#04 Report.
