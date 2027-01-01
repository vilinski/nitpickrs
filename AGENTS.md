# Instructions for agents

nitpickrs is a Rust command line program.
A coding agent calls it to ask a human a question (`ask`) or to get the notes of a human on a markdown plan (`review`).
The page opens in the overlay of the terminal agterm or ngterm, and the result comes back as 1 line of JSON.
The agent keeps discussions in the plan and runs `clean` after approval.

## Read first

- `docs/plans/20261209-nitpickrs-mvp.md` holds the decisions, the formats and the open steps. Read the part for your task before you change code.
- `docs/plans/20261231-live-review.md` holds the protocol of the live review: the calls, the server and the life of a message.
- `docs/design/review-page.html` is the design reference of the review page. Do not change the look on your own idea.

## Layout

| Path | Content |
|---|---|
| `src/main.rs` | The command line and the exit codes |
| `src/question.rs`, `src/page.rs` | The input format of `ask` and its page |
| `src/question/option.rs`, `src/question/picture.rs`, `src/question/tests.rs` | The options with their indented lines, the pictures with their limits, and the unit tests of the parser |
| `src/markdown/fence.rs`, `src/markdown/list.rs`, `src/markdown/table.rs` | The code fences for the parser of `ask`, and the lists and tables of the renderer |
| `src/markdown.rs`, `src/review.rs` | The Markdown renderer with block addresses, and the page of a review |
| `src/live.rs`, `src/live/state.rs`, `src/live/place.rs`, `src/live/screen.rs`, `src/live/server.rs`, `src/live/server/call.rs`, `src/live/client.rs`, `src/live/registry.rs` | The live review: the messages and their rules, the places of the messages after an edit, the place of the page (overlay or web view of the caller), the server process, the requests of the calls, the call of the agent, and the file that leads a later call to the server |
| `src/wire.rs` | The HTTP parts that `ask --http` and the live review share |
| `src/markdown/discussion.rs`, `src/clean.rs` | Discussion markers, preview and cleanup of the plan in place |
| `src/markdown/mermaid.rs`, `src/diagram.rs`, `src/diagram/address.rs`, `src/diagram/clean.rs`, `src/diagram/shape.rs`, `src/diagram/theme.rs` | Mermaid blocks: the render to an inline SVG, the addresses of nodes and edges, the cleaner of the SVG, the shapes of the nodes and the colors of the design |
| `src/diagram/repair.rs`, `src/diagram/repair/end_markers.rs`, `src/diagram/repair/label_gap.rs`, `src/diagram/repair/arrow_end.rs`, `src/diagram/repair/labels.rs` | The repairs of the layout before the draw: the state end dots, the gap beside a flowchart label, the end of a flowchart arrow, and the labels that touch |
| `src/presenter.rs`, `src/presenter/overlay.rs` | The calls to `agtermctl` and `ngtermctl`, and the options of the overlay |
| `src/presenter/http.rs` | The server of `ask --http`: the page on 127.0.0.1 for a caller without a terminal |
| `src/flow.rs`, `src/answer.rs` | The wait for the answer and the output JSON |
| `assets/` | The scripts and styles of the pages. They are built into the program. `page.js` and `page.css` are for `ask`. `live.js`, `blocks.js` and `review.css` are for `review`. Both use `bridge.js` and `theme.css` |
| `tests/` | Tests of the command line, the pages (with Node.js) and, in `tests/live/`, the real terminal |

## Checks

Run these before each commit. All must pass.

```sh
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo test
```

The page tests need Node.js on `PATH`.

After a change to a page or to the presenter, also run the live tests.
They need a running agterm and open their own background session.

```sh
cargo test \
  --test live \
  -- --ignored
```

## Rules

- No `unwrap()` or `expect()` outside tests. Return a `Result` with an error type made with `thiserror`.
- Each public item has a doc comment. Clippy runs with the lints of `Cargo.toml`; use `#[expect(..., reason = "...")]`, not `#[allow]`.
- A Rust file has at most 500 lines (`tests/file_size.rs`). Split a file by responsibility before it reaches the limit.
- A page is 1 file without external resources. `tests/page.rs` and `tests/review_page.rs` limit its size.
- agterm and ngterm differ only in 4 names. Add each terminal call through the name table of the presenter, for both terminals.
- The output is 1 line of compact JSON on stdout. Messages for people go to stderr. Do not change an exit code or a field name without a decision of the owner.
- Write text for people (docs, comments, messages) in short sentences and active voice, with 1 word for 1 meaning. Do not use the em dash.
- Do not write a `CHANGELOG.md` by hand.
- Commit messages have no `Co-Authored-By` line.

## Release

Set the version in `Cargo.toml`, run the checks, commit, and push the tag `v<version>`.
The skill for Claude Code and Codex is the plugin `nitpickrs` in the repository `vilinski/skills`; update its install command after a release.
