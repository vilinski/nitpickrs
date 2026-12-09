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
- **Display:** ngterm overlay first (`ngtermctl session overlay open --html`). A bb plugin follows.
  The presenter sits behind one trait so a local HTTP server or a native window can be added.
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
Exact syntax is decided in step 3.

## Output format (draft)
```json
{"status":"answered","a":{"q1":["redis"],"note":"only prod"}}
{"status":"reviewed","notes":[{"at":"h2:Rollout/p3","quote":"switch DNS","note":"who owns this?"},
                              {"at":"diagram1/node:Cache","note":"missing TTL"}]}
```
Locators are stable block ids (heading path plus paragraph index), not CSS paths.

## Steps

### 1. Spike: Mermaid node ids
Render a flowchart, sequence and state diagram with `mermaid-rs-renderer`. Check that nodes and
edges carry stable ids or labels in the SVG. If not, map nodes by label text, or patch the
crate output. Result decides how diagram annotation works.

### 2. Spike: overlay round trip
Open a static HTML page with `ngtermctl session overlay open --html --js --block`. Submit a
JSON value with `ngterm.request('session.overlay.submit', ...)`. Confirm exit codes for answer,
dismiss and slot-taken. Measure start-to-visible time.

### 3. MVP: ask
Parser for the input format, page template, option cards (label, subtitle, pros, cons,
recommended), single and multi select, free note. `nitpickrs ask FILE`. Presenter trait with
the ngterm presenter. Tests: parser, page golden file, answer JSON.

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
- Input syntax details (step 3).
- Does bb need an HTTP presenter instead of a plugin-owned view?
- License: MIT or Apache-2.0 (suggest the Rust standard dual license).
- Do not copy Huddle code. Its license is unknown.
