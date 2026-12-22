```toml
key = "lesson-2"
kind = "lesson"
number = 2
state = "replaced"
version = "v-f7a43104077bca00"
seq = 1
author = "foreman"
human = false
adr = false
title = "stack: docs; role: analyst"
short = "A negative grep check that proves old text is gone must match the whole old sentence, not a short phrase. Before you write it, run it against the base branch: the phrase must match only in lines the Ticket removes. A short phrase like 'stay open' can also match a decision that the Ticket forbids changing, and then no Run can make the check green."
cue_role = "analyst"
cue_stacks = ["docs"]
at = 2026-12-16T19:50:43Z
```

Cue: stack: docs; role: analyst
Lesson: A negative grep check that proves old text is gone must match the whole old sentence, not a short phrase. Before you write it, run it against the base branch: the phrase must match only in lines the Ticket removes. A short phrase like 'stay open' can also match a decision that the Ticket forbids changing, and then no Run can make the check green.
Evidence: Ticket 2 (planstatus#01), Runs 2 and 3: check `! grep -q 'stay open'` also matched master line 67 (a decision), so the correct diff stayed red.

