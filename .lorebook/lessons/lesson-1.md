```toml
key = "lesson-1"
kind = "lesson"
number = 1
state = "replaced"
version = "v-4a748531853f6ba2"
seq = 1
author = "analyst"
human = false
adr = false
title = "role: analyst"
short = "When a check proves that a removed sentence is gone with `! grep`, grep a phrase that occurs only in that sentence. First run the grep on master to see that it matches only the line to remove. A short phrase such as 'stay open' also matches text that the bounds protect, so the check can never pass."
cue_role = "analyst"
at = 2026-12-16T19:49:52Z
```

Cue: role: analyst
Lesson: When a check proves that a removed sentence is gone with `! grep`, grep a phrase that occurs only in that sentence. First run the grep on master to see that it matches only the line to remove. A short phrase such as 'stay open' also matches text that the bounds protect, so the check can never pass.
Evidence: Ticket planstatus#01: `! grep -q 'stay open'` also matched the decision on line 71 of docs/plans/20261209-nitpickrs-mvp.md, which the bounds forbid to change.

