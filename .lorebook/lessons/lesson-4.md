```toml
key = "lesson-4"
kind = "lesson"
number = 4
state = "active"
version = "v-315a2eb01ec65d4b"
seq = 1
author = "foreman"
human = false
adr = false
title = "stack: rust"
short = "Before you run the live tests against agterm on a Mac, check `ioreg -r -k AppleClamshellState -d 1`. When it says Yes, the lid is closed: do not run the live tests. Each run wakes the Mac fully and macOS then sleeps for about 16 minutes, so the test seems to hang and the Run reaches its time limit. Say in the Report that the live tests could not run because the lid is closed. When a command takes many minutes with no output, read `pmset -g log` for Sleep lines before you look for a bug in the code."
cue_stacks = ["rust"]
at = 2026-12-18T02:24:02Z
```

Cue: stack: rust
Lesson: Before you run the live tests against agterm on a Mac, check `ioreg -r -k AppleClamshellState -d 1`. When it says Yes, the lid is closed: do not run the live tests. Each run wakes the Mac fully and macOS then sleeps for about 16 minutes, so the test seems to hang and the Run reaches its time limit. Say in the Report that the live tests could not run because the lid is closed. When a command takes many minutes with no output, read `pmset -g log` for Sleep lines before you look for a bug in the code.
Evidence: Run 69 of taskbox#01: 4 live test runs, each followed by 'Clamshell Sleep' and 'Maintenance Sleep' in pmset -g log; the same test failed the same way on the base code.
Guard: r58

