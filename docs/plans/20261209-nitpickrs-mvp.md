# nitpickrs: interactive dialogs and annotation for coding agents

Status: plan, nothing built. Origin: brainstorm 2026-12-09.

## Goal
One small Rust binary that a coding agent calls to ask a human something, or to get a human
review of a plan. The human answers in an HTML page. The answer comes back as compact JSON.

Three uses, one shell:
1. **Ask** — options with pros and cons, free text, multi-select (what Huddle does).
2. **Plan review** — render a markdown plan; the human selects any block or text and adds a note.
3. **Diagram review** — Mermaid diagrams render to SVG; the human annotates single nodes and edges.

Targets: Claude Code and bb. Both call the CLI through bash. bb gets a thin TypeScript plugin
later.

## Decisions (from the brainstorm)
- **Rust CLI + static HTML.** Vanilla JS in the page, about 10-15 KB. No WASM.
- **Display:** agterm or ngterm overlay first (`agtermctl session overlay open --html` or
  `ngtermctl session overlay open --html`). A bb plugin follows.
  The presenter sits behind one trait so a local HTTP server or a native window can be added.
- **Floating panel (R-4):** the page opens as a floating panel with a frame, not as a full-pane
  overlay. The presenter passes `--size-percent 60 --width 768` to `overlay open`
  (768 = the `main` width 720 plus the body padding 2 x 24).
  After render, the page measures its content height and calls `session.overlay.resize` for its
  own panel, so the panel fits the content. agterm caps the panel at 80% of the session; longer
  content scrolls inside the panel. A failed resize is ignored: the panel keeps its current size.
  The resize height is in points, but the page measures CSS pixels, so the page multiplies its
  content height by the page zoom, which is one value for all HTML overlays (R-7).
  It reads the zoom from `htmlOverlays[].zoom` (the first entry with a valid zoom counts)
  in the reply to the `tree` request, again before each fit, so the panel also follows a zoom
  change in an open page. Without a readable zoom the page uses 1.
  The panel width stays 768 points at each zoom.
- **agterm and ngterm (R-1):** both terminals have the same overlay subcommands, options,
  `--block` exit codes (0, 2, 1) and result JSON `{pageID, outcome, value}` (checked 2026-12-09).
  Only 4 names differ:

  | | agterm | ngterm |
  |---|---|---|
  | command | `agtermctl` | `ngtermctl` |
  | environment | `AGTERM_ENABLED`, `AGTERM_SESSION_ID` | `NGTERM_ENABLED`, `NGTERM_SESSION_ID` |
  | page object | `window.agterm` | `window.ngterm` |
  | HTML attribute | `data-agterm` | `data-ngterm` |

  One presenter uses a name table for both. Detection tries agterm first, then ngterm.
  The page uses the page object that exists.
- **Waiting (R-1, changed by R-8):** `nitpickrs ask` does not use `--block`, because a coding
  agent's shell call ends after about 2 minutes. It opens the page and polls the result until
  `--timeout`. Then it closes the page and returns `timeout`. A late answer is not possible:
  the agent asks again. There is no `wait` command (decision of the owner in R-8).
  The agent must keep `--timeout` below the limit of its own shell call. If that call is stopped
  first, the overlay stays open and nobody can fetch its answer.
- **Closing (R-6, R-8):** the overlay must not stay open after `ask` ends, because it blocks the
  overlay slot of the session for the next `ask`.
  - Send: `ask` reads the submitted value first and then closes the overlay with
    `session overlay close`. This order cannot lose the answer. A failed close is ignored:
    the answer and the exit code stay the same.
  - Timeout (R-8): `ask` closes its own overlay and then reads the result one more time.
    A valid answer from the last second is returned as `answered`. Everything else is `timeout`:
    a page that is still open, a failed close, a failed second read, an invalid value, and also
    `dismissed`, because the terminal reports a page that `ask` closed as dismissed.
    An unfinished note is lost.
  - Escape: the page asks the terminal to close its own overlay (`session.overlay.close`).
    The outcome is `dismissed` (exit 2), the same as a click on the close button of the panel.
    Escape also works in the note field, and it discards the note.
  - A failed Send or a failed Escape keeps the page open and shows the error text.
  - A dismissed page is already closed, so nitpickrs sends no close command for it.
  - The ngterm branch uses the same commands through the name table. It is not checked on a real
    ngterm (decision of the owner); agterm comes first.
- **License (R-1):** `MIT OR Apache-2.0`.
- **Mermaid:** `mermaid-rs-renderer` (crate, SVG output, no browser). Fallback: the agent writes
  inline SVG with `data-id` attributes.
- **Name:** crate and binary `nitpickrs`. Free on crates.io and npm on 2026-12-08. GitHub not checked.
- **Why not WASM:** the overlay is already a web view with JS. Annotation is DOM work. A form UI
  gains nothing from WASM and the toolchain costs more than it saves.

## Why build it (honest)
lavish-axi (MIT, Node) already does element annotation, Mermaid-to-Excalidraw and a token-lean
CLI. Reasons to build anyway:
- single Rust binary, no Node;
- ngterm overlay and pane placement instead of a browser;
- diagram nodes as annotation targets, returned as compact text (no PNG or `.excalidraw` files);
- clear option cards as in Huddle.

If the spikes below fail, stop and use lavish for plan review.

## Token goals
Measured baseline (Huddle, 2026-12-08): `SKILL.md` 19 KB, rendered page 76 KB, render 50 ms.
- Skill stub below 1 KB. Details through `nitpickrs --help <topic>` on demand.
- Input: markdown with frontmatter, not nested JSON. Example in "Input format".
- Output: minimal JSON. Example in "Output format".
- Success criterion: the agent prompt for one ask is under 300 tokens and the answer under 100.

## Input format (draft)
````markdown
---
ask: Which store for sessions?
---
- *Redis | already runs the job queue
  + sub-ms reads
  - another service
- Postgres table | no new service
````
Plan review takes a plain `.md` file. Diagrams use fenced ` ```mermaid ` blocks.

Ask syntax (decided in step 3, R-1):
- One question per file.
- Frontmatter between two `---` lines, only `key: value` lines.
  `ask:` (required) is the question. `multi: true` allows more than one option (default `false`).
- An option is a line that starts with `- ` at column 0: `- Label` or `- Label | subtitle`.
  A `*` directly before the label marks the recommended option.
- Indented lines below an option: `+ text` is a pro, `- text` is a con.
- The option id is the slug of the label: Unicode letters and digits in lowercase (so `Ревью плана` gives `ревью-плана`), other runs become `-`.
  A label without any letter or digit, such as `!!!`, is an error.
- Every page has a free note field.

Ask page behaviour (R-3):
- The recommended option is selected when the page opens.
  In multi select, every option with `*` is selected.
  In single select, only the first option with `*` is selected.
- The whole card is the selection control.
  The radio button or checkbox is hidden visually but stays in the Tab order.
  A selected card shows an accent border and a check mark; keyboard focus shows a ring on the card.
- In single select, a click on the selected card clears the selection, so the owner can send only a note.
  The keyboard (Tab, Space, arrow keys) selects as a normal radio button and does not clear.
- A preselected option counts as an answer: Send is active at once, and Ctrl+Enter sends it.
  The answer JSON does not show whether the owner or the default chose the option.

## Output format (draft)
```json
{"status":"answered","a":{"q1":["redis"],"note":"only prod"}}
{"status":"reviewed","notes":[{"at":"h2:Rollout/p3","quote":"switch DNS","note":"who owns this?"},
                              {"at":"diagram1/node:Cache","note":"missing TTL"}]}
```
Locators are stable block ids (heading path plus paragraph index), not CSS paths.

Ask output (R-1): `q1` is the key of the one question; `note` is left out when empty.
An answer with only a note has an empty `q1`, for example `{"q1":[],"note":"..."}` (R-3).
```json
{"status":"answered","a":{"q1":["redis"],"note":"only prod"}}
{"status":"dismissed"}
{"status":"timeout"}
```
Exit codes: 0 answered, 2 dismissed, 3 no terminal found or overlay slot taken,
4 timeout (R-8), 1 any other error.

## Steps

### 1. Spike: Mermaid node ids
Render a flowchart, sequence and state diagram with `mermaid-rs-renderer`. Check that nodes and
edges carry stable ids or labels in the SVG. If not, map nodes by label text, or patch the
crate output. Result decides how diagram annotation works.

### 2. Spike: overlay round trip
Open a static HTML page with `agtermctl` or `ngtermctl session overlay open --html --js --block`.
Submit a JSON value with `agterm.request` or `ngterm.request('session.overlay.submit', ...)`.
Confirm exit codes for answer, dismiss and slot-taken. Measure start-to-visible time.
Status (R-1): not built as a spike; the help of `agtermctl` and the owner's check on 2026-12-09
answer the protocol questions, and the MVP polls instead of `--block`.

### 3. MVP: ask
Parser for the input format, page template, option cards (label, subtitle, pros, cons,
recommended), single and multi select, free note.
`nitpickrs ask FILE [--timeout SECS]` (default 90 seconds). Presenter trait with one terminal presenter for agterm and ngterm.
Tests: parser, page golden file, answer JSON, name table of both terminals.
No test needs a terminal. R-1 builds only this step; steps 1, 2 and 4 to 7 stay open.

### 4. Plan review
Render markdown with `pulldown-cmark`. Give every block a stable id. JS: click a block or select
text, open a note card, queue notes, send. Output as above. Re-run after the agent edits the
plan: show notes again on matching blocks.

### 5. Diagram annotation
Render Mermaid blocks to inline SVG. Same note JS on SVG nodes and edges. Depends on step 1.

### 6. bb plugin
TypeScript plugin with `bb.agents.registerTool` that runs the binary and returns the JSON.
Check first that a plugin can run a blocking process and show the page. bb on Linux is alpha
and its plugin guide was not readable on 2026-12-08, so read `docs/` and `examples/plugins/`
in get-bb/bb before starting.

### 7. Claude Code integration
Skill stub plus an optional hook on `ExitPlanMode` that opens the plan review.

## Risks
- `mermaid-rs-renderer` may lack stable node ids or some Mermaid types. Mitigation: step 1,
  inline SVG fallback.
- bb plugin API for UI and tools is unverified. Mitigation: step 6 starts with reading the docs.
- Page look is built from scratch. Slider and chart blocks from Huddle are out of scope.
- lavish may be good enough. Mitigation: the spikes are one day each; decide after them.

## Out of scope for the MVP
WASM, live Mermaid editing, Excalidraw whiteboards, sliders and charts, a second presenter
(HTTP or native window), a web gallery.

## Open questions
- Does bb need an HTTP presenter instead of a plugin-owned view?
- Do not copy Huddle code. Its license is unknown.
