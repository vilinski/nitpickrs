```toml
key = "lesson-5"
kind = "lesson"
number = 5
state = "active"
version = "v-fee4a2d80f0577a3"
seq = 1
author = "foreman"
human = false
adr = false
title = "stack: docs; role: analyst"
short = "When a `! grep` check proves that old text is gone, grep the whole old sentence, not a short phrase. First run the grep on the base branch: it must match only lines that the Ticket removes, or no Run can make the check green."
cue_role = "analyst"
cue_stacks = ["docs"]
at = 2026-12-22T18:02:41Z
```

Cue: stack: docs; role: analyst
Lesson: When a `! grep` check proves that old text is gone, grep the whole old sentence, not a short phrase. First run the grep on the base branch: it must match only lines that the Ticket removes, or no Run can make the check green.
Evidence: Ticket planstatus#01: `! grep -q 'stay open'` also matched the decision on line 71 of docs/plans/20261209-nitpickrs-mvp.md, which the bounds forbid to change.; Ticket 2 (planstatus#01), Runs 2 and 3: check `! grep -q 'stay open'` also matched master line 67 (a decision), so the correct diff stayed red.

