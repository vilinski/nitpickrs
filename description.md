Доделать askrich#01 в новой сессии

Finish the Ticket askrich#01 in a fresh session. Its old session is blocked by the compact guard of the person after 3 compactions. The product code is written, but it is not tested.

## Start
1. Read the full Ticket with `cm ticket show 53`. Its scope, bounds, criteria, live test, text rules and hand check all hold here.
2. The work so far is commit 9b26b1a on the local branch `cm/askrich-01`. If `git merge-base --is-ancestor 9b26b1a HEAD` fails, run `git merge cm/askrich-01` first. Do not write the product code again.

## Fix first
- `src/presenter/tests/status.rs:189`: the call of `ask` lacks the number of questions. Use `ask(&mut presenter(&f, &root), render, 1, Duration::ZERO)`. Leave the call of `review` in line 194 as it is.
- `src/diagram.rs:95`: clippy refuses the name `notes` beside `nodes` (line 143). Rename it to `with_notes` in the function `draw`.
- Then run `cargo clippy --all-targets --locked -- -D warnings` and `cargo test --locked --lib`. More errors can show after these two.

## Then, in this order
1. If `tests/golden/ask.html` is out of date, update it with `UPDATE_GOLDEN=1`. This must not rewrite `tests/golden/ask-main.html` and `tests/golden/multi-main.html`. Prove that both come from the unchanged code: compare them with the `<main>` that the code at bbbff1e makes, and put the evidence into the Report.
2. Write the 13 tests in `tests/ask_visuals.rs` with the exact names of askrich#01, the fixture `tests/fixtures/ask-visuals.md`, its pictures, and the new scenarios in `tests/review_harness.js`.
3. Write `http_ask_returns_several_answers` in `tests/http.rs` and `ask_visuals_page_has_the_fake_terminal` in `tests/pictures.rs`.
4. Write the live test `ask_with_visuals_and_two_questions_answers` in `tests/live/`. Before a live run, check the lid with `ioreg -r -k AppleClamshellState -d 1`. If the lid is closed or no agterm runs, do not run the live tests and say so in the Report.
5. Update `README.md`, the help text of `ask --timeout`, the file table of `AGENTS.md` and `docs/plans/20261209-nitpickrs-mvp.md`. Put the new `SKILL.md` text into the Report.
6. Do the hand check of `target/pages/ask-visuals.html` in both themes, as askrich#01 says.

## Keep the session small
The old session compacted 3 times in about 15 minutes, and the guard blocks a session at the third time. Read only the line ranges that you need, send long command output to a file and read its end, and run the narrow test of each step. Make a local commit after each step. Do not turn the guard off.

## Bounds
`review` does not change. No push, tag or release. No new exit code and no other JSON field.