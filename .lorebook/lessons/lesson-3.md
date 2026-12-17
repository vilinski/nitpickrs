```toml
key = "lesson-3"
kind = "lesson"
number = 3
state = "active"
version = "v-20b13d04e23397d5"
seq = 1
author = "analyst"
human = false
adr = false
title = "role: analyst"
short = "In a plan, give each automatic criterion a fixed test name in the Ticket text and filter the `checks` line on these names with `-- --exact <names>` and a grep on the exact count of passed tests. A filter on a word, or a whole test file that exists already, passes when the new test is missing. Do not grep a page for `http://`: an inline SVG has the namespace `http://www.w3.org/2000/svg`. In the plan task the Draft is accepted: do not send a `draft` edit there; put a correction of a Spec sentence into the Ticket text."
cue_role = "analyst"
at = 2026-12-17T23:56:10Z
```

Cue: role: analyst
Lesson: In a plan, give each automatic criterion a fixed test name in the Ticket text and filter the `checks` line on these names with `-- --exact <names>` and a grep on the exact count of passed tests. A filter on a word, or a whole test file that exists already, passes when the new test is missing. Do not grep a page for `http://`: an inline SVG has the namespace `http://www.w3.org/2000/svg`. In the plan task the Draft is accepted: do not send a `draft` edit there; put a correction of a Spec sentence into the Ticket text.
Evidence: ticket timeline#01 (Request 52): the plan check refused its first plan for the 3 check points, and the daemon refused a `tldr` edit with `draft.accepted`.

