# nitpickrs: interactive dialogs and annotation for coding agents

Status: version 0.3.1 is released (tag `v0.3.1`). Steps 1, 3, 4, 5 and 7 are done. Step 6 is open: its HTTP presenter is done in this repository, the plugin is not. Origin: brainstorm 2026-12-09.

Not checked:
- ngterm on a real ngterm. Only the name table and the unit tests cover it.
- The `ExitPlanMode` hook from start to end: Claude Code leaves plan mode, the review page opens, and the notes come back to Claude.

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
  The presenter sits behind one trait. The local HTTP server for bb is the second presenter (step 6).
  A native window can be added.
- **Floating panel (R-4):** the page opens as a floating panel with a frame, not as a full-pane
  overlay. The presenter passes `--size-percent 60 --width 768` to `overlay open`
  (768 = the `main` width 720 plus the body padding 2 x 24 of the `ask` page; the `review` page uses the full 768, R-16).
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
  | environment | `AGTERM_ENABLED`, `AGTERM_SESSION_ID`, `AGTERM_PANE_ID` (R-15) | `NGTERM_ENABLED`, `NGTERM_SESSION_ID`, `NGTERM_PANE_ID` (R-15, not checked) |
  | page object | `window.agterm` | `window.ngterm` |
  | HTML attribute | `data-agterm` | `data-ngterm` |

  One presenter uses a name table for both. Detection tries agterm first, then ngterm.
  The page uses the page object that exists.
- **Waiting:** Both commands poll the terminal for the page result.
  The page owns the countdown and can pause indefinitely.
  If the shell stops the command first, the overlay can stay open and the agent loses the answer.
- **Signal "the agent waits for you" (R-15):** while a page of `ask` or `review` is open, the session has the
  status `blocked`, so the sidebar of the terminal shows that the agent waits for the human.
  - After the overlay opened, nitpickrs reads the current status from `tree --json` and runs
    `session status blocked`. When the page is done, it sets the earlier status again, also after an error.
    When the overlay does not open, the status stays as it is.
  - A session in the tree without a `status` field was `idle`. When the session is not in the tree,
    or the tree cannot be read, the status after the page is `active`.
  - Only the state comes back, not the blink, color or shape of the earlier status.
  - Both calls pass `--pane-id` with the value of `AGTERM_PANE_ID` when it is set, so the signal belongs to the right pane.
  - A failed status command changes neither the result nor the exit code.
  - nitpickrs sends no macOS notification and asks for no sound. A sound that the human set for `blocked` in the terminal still plays.
  - When the shell of the agent stops nitpickrs, the status stays `blocked` until the agent or the human changes it.
  - ngterm gets the same commands through the name table. `NGTERM_PANE_ID` and the status command of ngterm are not checked.
- **Closing (R-6, R-8):** the overlay must not stay open after `ask` ends, because it blocks the
  overlay slot of the session for the next `ask`.
  - Send: `ask` reads the submitted value first and then closes the overlay with
    `session overlay close`. This order cannot lose the answer. A failed close is ignored:
    the answer and the exit code stay the same.
  - Timeout: The page submits the current input before the program closes the overlay.
    When the user has unfinished text, the program offers another round.
  - Escape: the page asks the terminal to close its own overlay (`session.overlay.close`).
    The outcome is `dismissed` (exit 2), the same as a click on the close button of the panel.
    Escape also works in the note field, and it discards the note.
    An open theme menu takes the first Escape and closes; the page stays open.
  - A failed Send or a failed Escape keeps the page open and shows the error text.
  - A dismissed page is already closed, so nitpickrs sends no close command for it.
  - The ngterm branch uses the same commands through the name table. It is not checked on a real
    ngterm (decision of the owner); agterm comes first.
- **Live check (R-11):** the owner does not check page changes by hand.
  `cargo test --test live -- --ignored` checks the pages in a real agterm, and hansolo runs it in
  `verify.command` after the normal tests (decision of the owner).
  - Each test creates its own background session with a unique name, runs the real `nitpickrs`
    binary against it and always closes it. The session runs a `sleep` command, so it also closes
    by itself when the test is killed. The test never selects or changes another session.
  - The session name is `np-live-<pid>-<number>`. The test finds leftover sessions by their ids, not
    by name, and fails when one of them stays open. So the owner does not check this by hand. A
    session with another name, such as `np-live-check`, is not from the test, and the test never
    closes it.
  - A wrapper for `agtermctl`, first in `PATH`, adds a scenario script to the page and then runs the
    real `agtermctl`. The program has no code for the test.
  - The script clicks and types inside the page. So the check does not prove the behaviour of a
    real mouse or a real keyboard.
  - It runs at the current page zoom, because agterm has one zoom for all pages.
    `tests/fit_harness.js` covers other zoom values.
  - Without a running agterm the live check fails with a clear message. It is never skipped.
    It wakes a sleeping display, because agterm starts no terminal while the display sleeps.
  - The plain `cargo test` needs no terminal.
  - The test gives `nitpickrs` the pane id of its own session, never the one of the pane that runs the test (R-13).
    Otherwise the status signal (R-15) could reach a pane of the owner.
- **Pictures for the report (R-11):** `cargo test` writes the pages with a fake terminal to
  `target/pages/`. `review.html` opens with notes in the queue, marked blocks and an open note card (R-13). The check role of hansolo opens them in the Chromium from the Playwright cache,
  without a window, and adds pictures to the report. The owner judges only the look, from a picture.
  Chromium is not the web view of agterm, so small differences are possible.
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
- A file has 1 to 9 questions. Each starts with its own frontmatter (askrich).
- Frontmatter between two `---` lines, only `key: value` lines.
  `ask:` (required) is the question. `multi: true` allows more than one option (default `false`).
- An option is a line that starts with `- ` at column 0: `- Label` or `- Label | subtitle`.
  A `*` directly before the label marks the recommended option.
- Indented lines below an option: `+ text` is a pro, `- text` is a con.
- The option id is the slug of the label: Unicode letters and digits in lowercase (so `Ревью плана` gives `ревью-плана`), other runs become `-`.
  A label without any letter or digit, such as `!!!`, is an error.
- Every page has a free note field.

Context, diagrams, pictures and several questions (askrich):
````markdown
---
ask: How does the user move between the pages?
---
The settings have **4 pages** today.

- *Sidebar | the list stays visible
  + room for more pages
  ![The sidebar on the left](sidebar.png)
- Tabs
  ```mermaid
  flowchart LR
    General --> Colors
  ```
---
ask: When does a change become active?
multi: true
---
- *At once
- After Apply
````
- The context is the markdown between the frontmatter and the first option.
  It uses the renderer of `review`, without note buttons and block addresses.
  A list in it starts with `* `, and a rule is `***`. An image in it shows only its text.
- A line inside a code fence never starts an option or a question.
- After the first option, only options, their indented lines and the next question are valid.
  Other text is an error with its line number.
- `![text](path)` below an option is a picture. The path starts at the folder of the question file.
  The page embeds the file as a `data:` address, so it stays 1 file without external resources.
  PNG, JPEG, WebP and GIF are valid, and the content of the file decides, not its name.
  SVG is not valid because it can hold active content. A web address is not valid.
- A `mermaid` fence below an option is its diagram.
  A diagram that does not render shows as a code block.
- Limits: 3 pictures and 1 diagram for an option, 2 MiB for a picture, 8 MiB for all pictures of a page, 9 questions in a file.
  A file above a limit is an error with exit code 1.
- A page with several questions has 1 note and 1 Send button. Send shows how many questions have an answer.
  Selecting an option restarts the countdown there. With 1 question, only typing restarts it.
- Sliders and charts stay out. An option with a picture or a diagram covers the need without a new input type.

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
With several questions, `a` has 1 key for each question, in the order of the file.
A question without an answer has an empty list. There is 1 `note` for the page.
```json
{"status":"answered","a":{"q1":["sidebar"],"q2":["at-once","after-apply"],"q3":[],"note":"keep it small"}}
```
Locators are stable block ids (nearest heading plus block kind and number), not CSS paths.

Review output (R-10):
```json
{"status":"reviewed","notes":[{"at":"h2:Rollout/p3","quote":"switch DNS","note":"who owns this?"}]}
{"status":"reviewed","notes":[]}
{"status":"timeout","notes":[{"at":"h2:Rollout/p3","quote":"switch DNS","note":"who owns this?"}]}
{"status":"timeout"}
{"status":"dismissed"}
```
- `reviewed` means that the human pressed Send. An empty `notes` list means "no remarks".
- `timeout` has `notes` only when the human had notes at the deadline or at the end of the idle time (R-15).
  The review is then not finished.
- `quote` is the selected text. Without a selection it is the first 80 characters of the block.
  Whitespace runs in a quote are one space. A block without text gives no `quote`.
- The output holds only the notes of this run.
  The agent writes the discussion into the Markdown plan between reviews.

Block addresses (`at`, R-10):
- A heading is `h<level>:<heading text>`, for example `h2:Rollout`.
  The text is used as it is, also with `/` or `#` in it. An address is an opaque string.
- Every other block is `<nearest heading above>/<kind><number>`, for example `h2:Rollout/p3`.
  Before the first heading there is only `<kind><number>`, for example `p1`.
- Kinds: `p` paragraph, `li` list item, `tr` table row (the header row is `tr1`), `quote` block quote, `code` code block, `d` discussion.
  The number starts at 1 and counts each kind separately below its heading.
- A repeated heading (same level and text) gets a number: `h2:Rollout#2`, and its blocks `h2:Rollout#2/p1`.
- A block quote is one block with everything in it. Paragraphs in a list item belong to the item.
  Nested list items, and code blocks and tables in a list item, are blocks of their own.

Ask output (R-1): `q1`, `q2` and so on are the keys of the questions in file order; `note` is left out when empty.
An answer with only a note has an empty list for each question, for example `{"q1":[],"note":"..."}` (R-3).
```json
{"status":"answered","a":{"q1":["redis"],"note":"only prod"}}
{"status":"dismissed"}
{"status":"timeout"}
```
Exit codes: 0 answered, reviewed or cleaned, 2 dismissed, 3 no terminal found or overlay slot taken,
4 timeout (R-8), 1 any other error.

## Steps

### 1. Spike: Mermaid node ids
Render a flowchart, sequence and state diagram with `mermaid-rs-renderer`. Check that nodes and
edges carry stable ids or labels in the SVG. If not, map nodes by label text, or patch the
crate output. Result decides how diagram annotation works.

Status: done (mermaid#01, 2026-12-16).
The test is `tests/diagram_spike.rs`; the fixtures and its expected lines are in `tests/fixtures/diagram_spike/`.
The design reference is `docs/design/review-diagram.html`.

Each type has an edited copy: a new node and a new edge above the others, 1 changed label and 2 reordered lines.
The keys below come from `parse_mermaid`; each key starts with `diagram1/`.

| Type | Keys before the edit | Keys after the edit |
|---|---|---|
| flowchart | `node:Build node:Fix node:Review node:Start node:Test`, `edge:Start->Review edge:Review->Fix edge:Fix->Review edge:Review->Build edge:Build->Test edge:Build->Test#2` | `node:Build node:Draft node:Fix node:Review node:Start node:Test`, `edge:Draft->Start edge:Start->Review edge:Review->Fix edge:Review->Build edge:Fix->Review edge:Build->Test edge:Build->Test#2` |
| sequence | `node:Agent node:Nitpick node:Term`, `edge:Agent->Nitpick edge:Nitpick->Term edge:Term->Nitpick edge:Nitpick->Agent edge:Agent->Nitpick#2` | `node:Agent node:Nitpick node:Term node:User`, `edge:User->Agent edge:Agent->Nitpick edge:Nitpick->Term edge:Nitpick->Agent edge:Term->Nitpick edge:Agent->Nitpick#2` |
| state | `node:Idle node:Open node:Sent node:Waiting`, `edge:[*]->Waiting edge:Waiting->Open edge:Open->Sent edge:Open->Idle edge:Sent->[*] edge:Idle->[*]` | `node:Idle node:Loading node:Open node:Sent node:Waiting`, `edge:Loading->Waiting edge:[*]->Waiting edge:Waiting->Open edge:Open->Idle edge:Open->Sent edge:Sent->[*] edge:Idle->[*]` |

Result of each way: how many unchanged nodes and edges keep their key after the edit.

| Type | 1. Crate ids in the SVG | 2. Label text | 3. Patch from `parse_mermaid` and `layout` |
|---|---|---|---|
| flowchart | fail: nodes 0/4, edges 1/6 | fail: nodes 4/4, edges 2/6 | pass: nodes 4/4, edges 6/6 |
| sequence | fail: nodes 0/3, edges 1/4 | pass: nodes 3/3, edges 4/4 | pass: nodes 3/3, edges 4/4 |
| state | fail: nodes 0/4, edges 1/5 | fail: nodes 4/4, edges 2/5 | pass: nodes 4/4, edges 5/5 |

Way 1 fails: a node has no id and no group in the SVG.
An edge has `id="edge-N"`, and N is its position in the edge list, so a new edge above shifts all ids.
Way 2 fails: an edge without a label has no text, and 2 items with the same label cannot be told apart.
It passes on the sequence fixture only because each message there has a label.
Way 3 passes in all 3 types.

Chosen way: patch (way 3).
The edge order of `parse_mermaid` is the order of `layout.edges` and the N of `edge-N` in the SVG; the test asserts this.
The renderer adds `data-key` to each `<path id="edge-N">`.
For each node, the renderer adds a transparent `<rect data-key>` from the `layout.nodes` geometry, because the crate draws nodes without an id or a group.
The test asserts that the layout coordinates are the SVG coordinates.
Limit: when 2 edges of the same pair change their order, their `#n` keys change places too.
Limit: a sequence diagram draws each participant twice, at the top and at the bottom; the patch must cover both boxes.
Limit: a state diagram has `[*]` as the node ids `__start_*` and `__end_*`; the key uses `[*]`, and `[*]` gets no node key.

SVG elements and attributes that the crate writes (`tests/fixtures/diagram_spike/expected.txt`):
`circle`, `defs`, `g` (class, data-edge-id, data-label-kind, transform), `line`, `marker`, `path` (class, d, data-edge-id, id, marker-end, stroke attributes), `polygon`, `rect` (class, data-edge-id, data-label-kind, geometry, fill and stroke attributes), `svg` (height, viewBox, width, xmlns), `text` (fill, font-family, font-size, text-anchor, x, y) and `tspan` (dy, x).

License: MIT ("Copyright (c) 2026 mermaid-rs-renderer contributors"), mermaid-rs-renderer 0.3.1.

`cargo tree` with `default-features = false`: mermaid-rs-renderer 0.3.1 pulls in anyhow, fontdb (log, memmap2, libc, slotmap with the build dependency version_check, tinyvec, ttf-parser, core_maths, libm, and on other Unix targets only fontconfig-parser with roxmltree), json5 (ucd-trie), once_cell, regex (aho-corasick, memchr, regex-automata, regex-syntax), serde, serde_json and thiserror.
New to nitpickrs: anyhow, fontdb, log, memmap2, libc, slotmap, tinyvec, ttf-parser, core_maths, libm, json5, ucd-trie, once_cell, regex, aho-corasick, regex-automata, regex-syntax, version_check (build only), fontconfig-parser and roxmltree (both other Unix targets only).

Files written: layout and render write a font cache, the parser writes nothing.
With an empty `HOME` and `XDG_CACHE_HOME`, the crate writes `$XDG_CACHE_HOME/mmdr/font-cache/<hash>.font` (773236 bytes, a copy of 1 system font) and `<hash>.meta` (1 byte).
Without `XDG_CACHE_HOME`, it writes the same files under `$HOME/.cache`.
It writes nothing else in `HOME`.

Release binary: 1,695,760 bytes before, 6,468,288 bytes after (+4.77 MB).
The size after comes from a temporary copy where the crate is a normal dependency and `main()` renders 1 diagram; the copy is not committed.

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
No test of the plain `cargo test` needs a terminal; the live check (R-11) does.
R-1 built only this step. Steps 4 and 7 followed later; the status at the top gives the current state.
Status: done in 0.2.0.

### 4. Plan review
Render markdown with `pulldown-cmark`. Give every block a stable id. JS: click a block or select
text, open a note card, queue notes, send. Output as above. The agent keeps the discussion in the plan for the next review.

`nitpickrs review FILE.md [--timeout SECS] [--idle SECS]` (R-10, R-15):
- **Waiting:** The page owns the countdown.
  The default is 600 seconds for `review` and 90 for `ask`.
  A shell timeout can end the command before the page sends the answer.
- **Deadline:** Typing in the answer or adding, changing or removing a note restarts the countdown.
  The review page sends its notes 10 seconds before the end, or halfway through a timeout below 20 seconds.
  Each round ends after at most the larger of `--timeout` and 600 seconds of unpaused time.
  When the page has text in progress at expiry, the terminal offers another round for 30 seconds.
  Yes reopens the page with the text and all notes.
  No or no response returns `timeout` with the review notes.
- **Idle (R-15):** after `--idle` seconds without activity, 240 by default, the page sends its notes, also an empty list.
  If the user started a draft, the terminal offers to reopen the page after the idle time, too.
  Otherwise the result is `timeout` (exit 4), with the notes if there are any.
  Activity is typing, a click, a selection or scrolling, and it starts the idle time again. A mouse move alone does not count.
  When the deadline comes first, only the deadline counts. `--idle 0` is a usage error.
  `ask` has no idle detection (decision of the owner; it may follow after more experience).
- **Notes:** a click on a block or a text selection opens a note card at the block.
  Notes collect in a queue. The queue and Send are always visible at the bottom, and a queued note can be removed.
  A started note with text also goes with Send, and it goes into the queue when another block is opened.
- **Look (R-16):** the page follows the design `docs/design/review-page.html`: its colors, fonts, spacing and structure.
  - The page follows the system color theme (`prefers-color-scheme`), like the `ask` page (decision of the owner).
    The dark colors are the colors of the design. The light colors are in the light variant of the design.
  - **Theme menu (themeswitch#01):** a gear button at the top right of both pages opens a menu with System (the default), Light and Dark.
    - The choice sets `data-theme="light"` or `data-theme="dark"` on `html`. System removes the attribute, and the page follows `prefers-color-scheme`, also live.
    - The choice applies at once to the text and to the diagrams, without a reload. The queue, an open card and the scroll position stay.
    - The page saves the choice in `localStorage` under the key `nitpickrs.theme`. `assets/bridge.js` reads it in the head, before the first paint.
      A missing or failing storage does not break the page: it shows System.
      Known limit: in the agterm overlay, each access to `localStorage` of the file page throws a `SecurityError` (live test, 2026-12-17).
      So in agterm the choice does not stay for the next page. Each new page starts with System.
    - The menu has `role="menu"` and 3 `menuitemradio` items. A click outside, a choice and Escape close it. An open menu takes the first Escape.
    - On the review page the gear sits at the end of the top bar. On the `ask` page it is fixed at the top right.
  - Each color is one variable with `light-dark(LIGHT,DARK)`. `assets/theme.css` sets `color-scheme:light dark` on `:root`,
    and `[data-theme=light]` or `[data-theme=dark]` sets one scheme. So one palette serves the 3 modes.
    Both pages use the colors of the review design for text, backgrounds, cards, borders and the primary action.
    `assets/theme.css` defines these colors for both pages.
    A diagram gets the colors of the page through the `--dg-` names; its SVG has no fixed hex color.
  - These parts of the design are not in the page: the badge "A", the text "Queued for next agent run", all animations and transitions,
    `min-height: 100vh` (the panel fits the height of the page) and the sample text and script.
  - The page is one file without external resources. It does not include `assets/page.css`; only the `ask` page uses that file.
  - `assets/theme.css`, `assets/review.css`, `assets/bridge.js` and `assets/review.js` together have at most 24 500 bytes (decision of the owner: shorten the design, keep the limit; raised to 23 500 for the two color themes and to 24 500 for the HTTP bridge).
    If the space is too small, the rules for narrow windows go first and the hover colors second, never colors, fonts or spacing.
  - Where the design and the behavior of the page differ, the behavior wins: "Send without notes" stays possible,
    the note card opens directly at the block, and the queue scrolls from a fixed height.
- **Top bar (R-16):** it shows the file name, the number of notes and the time left, for example `8:42 left`.
  - Click the time on either page to pause the countdown, the round limit and the idle timer indefinitely.
    Click again to resume with the time left.
  - The number of notes is the same number as on the Send button, so a started note counts.
  - The clock shows the shortest time left until the page sends its notes, the idle time ends or the round limit applies.
    With the default values it starts at 4:00, and each activity sets it back to 4:00 until the timeout or round limit is nearer.
    Without a terminal the page has no deadline and shows no time.
- **Sections (R-16):** each top-level heading, of any level, starts a section that ends before the next top-level heading.
  Content before the first heading is a section without a name. Sections are not nested and do not change the block addresses.
  Each section has a button with three dots in the left margin. It opens the note card of the first block of the section, which is the heading.
- **Code blocks (R-16):** each code block shows line numbers, also a block with one line and the metadata block.
  The numbers come from CSS, so they are in no quote and in no note.
  The code has one color: syntax colors and a library for them are left out for now (decision of the owner, 2026-12-11).
- **Marker (R-14, changed by R-16):** a section with at least one queued note in it has a colored line on its left side until its last note is removed.
  The line does not show which block of the section has the note; Edit in the queue row leads to that block.
  The block of the open card has a light background. Discussions do not set the marker.
  A node or an edge of a diagram with at least one queued note shows the dot: a filled circle with a radius of 4 px in the accent color `var(--acc)`: #56c5c7 in dark, #00777d in light (d-0004).
  The dot of a node sits on the top right corner of its box, the dot of an edge at the middle of its path.
  The dot goes when the last queued note of that node or edge is removed.
  A note on the whole diagram, an open card and discussions give no dot.
  A click on a dot acts as a click on its node or edge.
- **Queue row (R-16):** it shows the name of the section, the quote and the note in one line, and cuts a long text.
  A row without the quote means a note for the heading itself or for a block without text.
- **Editing a queued note (R-14):** the note card opens at the block with the old text. Two ways lead there:
  the Edit button (a pen) in the queue row, or a click, Enter or text selection that gives the same block and the same quote
  as the queued note. Without such a note the card opens empty.
  So a block has at most one note for the whole block; a second note needs a text selection.
  Editing changes only the text. The note keeps its place in the queue, its address and its quote.
  Save, Send, the deadline and the opening of another card replace the old text, so a note never goes out twice.
  Cancel, Escape and an empty text field keep the old note. Removing a note closes the card that edits it.
- **Escape:** an open theme menu takes the first Escape and closes. After that, the order below applies.
  Escape closes an open card and drops its text; a queued note that the card edits stays unchanged.
  With an empty queue it closes the page.
  With notes in the queue the first Escape asks, and the second Escape closes the page without sending.
  The close button of the panel closes at once.
- **Discussions:** the agent puts each discussion after its block in the same file.
  The [README](../../README.md#keep-the-discussion-in-the-plan) specifies the markers.
  Open discussions show all messages.
  Resolved discussions start folded.
  A discussion has an address of its own, for example `h2:Storage/d1`.
  Its Reply button opens the note card below it. A click on its text opens nothing, so the text stays easy to select.
  The quote is the start of its messages.
  The agent adds the reply to that discussion.
  Preview shows the clean plan and keeps the notes and draft in memory.
  Escape closes Preview before it closes a card.
  After approval, `nitpickrs clean FILE.md` removes resolved discussions and marked deletions in place.
  It returns `{"status":"cleaned"}` on success.
  An open discussion, a resolved one whose last message is not from the agent, or an invalid marker stops cleanup with exit code 1.
- **Safety:** the page can run terminal commands, so nothing from the file becomes active content.
  Raw HTML shows as text, only `http` and `https` links are links, and an image shows its alt text.
  The terminal asks the human and then opens a link in the browser.
- **Mermaid:** a `mermaid` block shows flowcharts, sequence, state, timeline and Gantt diagrams as inline SVG. When it does not render, it shows as a code block with the address `diagram<n>`.
- **Known limit:** the queue lives only in the page. A reload of the page loses it.
  The theme menu changes the theme without a reload.
- **Live check (R-11, R-13, R-16, R-19):** the live test covers these points in agterm, and the owner checks none of them by hand:
  - a click on a heading, a paragraph, a list item, a table row and a code block, with the note card at that block;
  - text selection, Send, notes at the deadline, the order of Escape;
  - removing and editing a queued note, and the marker of blocks with queued notes, also on a table row;
  - discussion states and preview with a queued note and a draft;
  - the end after the idle time, with and without notes. The test session is in the background, so its page is hidden;
  - typing keeps the page open for longer than the idle time, and the page ends with the started note after the idle time from the last typing (R-19).
    A script does the typing;
  - the status `blocked` while a page is open, and the earlier status after it;
  - the number of notes and the time left in the top bar, the button of a section, the colored line of a section with a queued note,
    and a quote over two code lines without line numbers (R-16);
  - the panel height and the visible bottom bar, also in a long document;
  - notes on a node, an edge and the whole diagram, their quotes, the dots, a discussion below a diagram,
    and the colors of a node, of a node under the pointer and of the node of the open card (mermaid#03).

Status: done in 0.2.0.

### 5. Diagram annotation
Status: done
Render Mermaid blocks to inline SVG. Same note JS on SVG nodes and edges. Depends on step 1.
The Rust side (mermaid#02): the cleaned SVG, the addresses of nodes and edges, the fallback for invalid diagrams.
The page side (mermaid#03): a click on a node or an edge opens the note card below the diagram, with the label as the quote.
A click on the free area of the diagram gives a note on the whole diagram, with the start of the Mermaid source as the quote.
The node under the pointer and the node or edge of the open card take the colors of `docs/design/review-diagram.html`.
Text selection inside the picture and keyboard focus on single nodes are not part of this step.
The renderer puts the shape and the label of each node into `<g class="node" data-at data-q>` (mermaid#06).
The page script puts the hover and the open-card class on that group, and CSS colors its shapes.
The diagram block quotes the start of its Mermaid source in `data-q`.

A timeline period uses `node:<position>:<time>`, starting at 1.
Its quote includes the events.
A Gantt task uses `node:<id>` with the explicit or automatic task ID.
The bar and the label share a note.
Neither chart has edge notes.

The nodes have the color by meaning (diagramcolor#01).
The cleaner sets the scheme color of each node from its shape, in 1 place for the 3 diagram types:

- Flowchart: a rectangle is blue, a cylinder green, a diamond amber and a stadium violet. Each other shape is blue.
- State: each named state is blue. The start dot and the end dot stay grey.
- Sequence: the participants get blue, green, amber, violet and pink, then the order starts again. The top box and the bottom box of 1 participant have the same color.

The palette is in `assets/review.css` as `--dg-<color><f|s>` with `light-dark()`:

| Color | Dark fill | Dark border | Light fill | Light border |
|---|---|---|---|---|
| blue | #15243a | #4d8fe0 | #e8f1fd | #4a86d8 |
| green | #14301f | #4cc267 | #e6f5ea | #3f9a5a |
| amber | #38290f | #e0a83a | #fdf2de | #c98a1b |
| violet | #271f3d | #a585f0 | #f1eafb | #8a63d2 |
| pink | #3a1a24 | #f07595 | #fbe8ed | #c9506e |

Author colors win.
The `classDef`, `class`, `:::` and `style` lines of a flowchart or a state diagram can set the fill, the border and the text color of a node.
The cleaner decides each of the 3 colors on its own.
A color that fails the check does not go into the SVG, and the node keeps the scheme color for that property.
An author color equal to a theme color stays as written.
The check accepts these forms:

- `#rgb`, `#rgba`, `#rrggbb` and `#rrggbbaa`.
- `rgb()`, `rgba()`, `hsl()` and `hsla()` with only digits, dots, percent signs, commas, spaces and slashes inside.
- The CSS color names of a fixed list.

The stroke width, the dash pattern, the links, the subgraph styles and the edge styles of the source do not go into the SVG.

### 6. bb plugin
TypeScript plugin with `bb.agents.registerTool` that runs the binary and returns the JSON.
Check first that a plugin can run a blocking process and show the page. bb on Linux is alpha
and its plugin guide was not readable on 2026-12-08, so read `docs/` and `examples/plugins/`
in get-bb/bb before starting.

bb does not run inside agterm or ngterm, so the plugin uses the HTTP presenter: `ask` and `review` have the flag `--http`.

- The flag needs no terminal session. Without the flag nothing changes.
- When the page is ready, stderr gets the line `nitpickrs: page http://127.0.0.1:<port>/<token>/`.
- stdout, the field names and the exit codes stay the same. Exit code 3 also means that the server cannot start.
- The server listens only on 127.0.0.1. It refuses a wrong token (404), another `Host` (403) and a body above 1 MiB (413).
- `GET /<token>/` returns the page of the terminal path.
  `POST /<token>/submit` has the submitted value as its body, and `POST /<token>/close` dismisses the page.
  The first result counts. The reply goes out before the program ends.
- There is no native dialog, so the end of the time ends the run. `review` still returns its notes.
- The page owns the countdown. If nobody opens the page, or if it is closed before a result, the program waits until the caller stops it.
- Each open copy of the page has its own countdown, and the first result counts. So open the address in only 1 place at a time.
- A link in a plan opens in a new tab, so the page keeps the notes.
- After the result, the page shows "Done. You can close this page.", or "The time is up. You can close this page." after an automatic send.
  It hides the countdown and takes no more input, because the program cannot close it.

Status: the HTTP presenter is done. The plugin is open.

### 7. Claude Code integration
Skill stub plus an optional hook on `ExitPlanMode` that opens the plan review.
Status: done. The skill and the `ExitPlanMode` hook are in the plugin `nitpickrs` of the repository `vilinski/skills`, not in this repository.

## Risks
- `mermaid-rs-renderer` may lack stable node ids or some Mermaid types. Mitigation: step 1,
  inline SVG fallback.
- bb plugin API for UI and tools is unverified. Mitigation: step 6 starts with reading the docs.
- Page look is built from scratch. Slider and chart blocks from Huddle are out of scope.
- lavish may be good enough. Mitigation: the spikes are one day each; decide after them.

## Out of scope for the MVP
WASM, live Mermaid editing, Excalidraw whiteboards, sliders and charts, a native window
as presenter, a web gallery.

## Open questions
- Does bb need an HTTP presenter instead of a plugin-owned view? Yes, see step 6.
- Do not copy Huddle code. Its license is unknown.
