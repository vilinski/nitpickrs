# nitpickrs

[![CI](https://github.com/vilinski/nitpickrs/actions/workflows/ci.yml/badge.svg)](https://github.com/vilinski/nitpickrs/actions/workflows/ci.yml)
[![Version](https://img.shields.io/github/v/tag/vilinski/nitpickrs?label=version&sort=semver)](https://github.com/vilinski/nitpickrs/tags)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](#license)

Answer a coding agent’s questions and review its plans in your terminal.
The agent opens a dialog in the terminal overlay and gets your response as one line of JSON.

- [Ask a question](#ask-a-question) with `nitpickrs ask`.
  Choose an option, add a note, or do both.
- [Review a plan](#review-a-plan) with `nitpickrs review`.
  Attach notes to Markdown blocks or selected text.
  You can also comment on nodes and edges in Mermaid diagrams.
- [Clean the plan](#keep-the-discussion-in-the-plan) with `nitpickrs clean` after the last review.

In this example, you ask who will monitor the rollout and suggest a 24-hour session limit on the Redis node.

<img src="docs/screenshots/review.png" width="680" alt="Dark review dialog with a rollout note and a draft note on the Redis node in a Mermaid diagram.">

## Requirements

- The terminal [agterm](https://github.com/umputun/agterm) or ngterm. The program uses the overlay of the session that it runs in.
  Use `--http` for `ask` or `review` outside a terminal.
  The `clean` command needs no terminal.
- The Rust toolchain, for the installation.

## Install

```sh
cargo install \
  --git https://github.com/vilinski/nitpickrs \
  --tag v0.4.0 \
  --locked
```

For Claude Code and Codex there is a skill, the plugin `nitpickrs` of the marketplace [vilinski/skills](https://github.com/vilinski/skills):

```sh
claude plugin marketplace add \
  vilinski/skills
claude plugin install \
  nitpickrs@vilinski
```

## Ask a question

<img src="docs/screenshots/ask.png" width="680" alt="Dark question dialog with Redis selected over Postgres and a note to use Redis only in production.">

Save this question as `question.md`.

```markdown
---
ask: Where should we store sessions?
---
- *Redis | Already runs the job queue
  + Fast reads
  - Shares memory with the queue
- Postgres table | No new service
```

```sh
nitpickrs ask question.md
```

```json
{"status":"answered","a":{"q1":["redis"],"note":"Use Redis only in production."}}
```

| Syntax | Meaning |
|---|---|
| `ask: ...` in the frontmatter | The question |
| `multi: true` in the frontmatter | You can select several options |
| `- Label` at column 0 | An option |
| `- Label \| subtitle` | An option with a grey second line |
| `- *Label` | The recommended option. The page selects it at the start |
| indented `+ ...` and `- ...` | The pros and cons of the option above |

To send only a note, click the selected option to clear it.

The option ID uses the lowercase letters and digits of the label.
Each group of other characters between them becomes one hyphen.
For example, `C++ / Rust!` becomes `c-rust`.

### Context, diagrams and pictures

Markdown between the frontmatter and the first option is the context of the question.
The page shows it above the options: paragraphs, headings, tables, code and Mermaid diagrams.
A list in the context starts with `* `, because `- ` at column 0 starts an option.
Write a horizontal rule as `***`, because `---` starts a question.

An option can have pictures and a diagram below it, indented as the pros and cons.

````markdown
---
ask: How does the user move between the pages?
---
The settings have **4 pages** today.

| Page | Opened each week |
|---|---:|
| General | 1200 |

- *Sidebar | The list stays visible
  + Room for more pages
  ![The sidebar on the left](sidebar.png)
- Tabs
  ```mermaid
  flowchart LR
    General --> Colors
    Colors --> Keys
  ```
````

| Limit | Value |
|---|---|
| Pictures of an option | 3 |
| Diagrams of an option | 1 |
| Size of a picture | 2 MiB |
| Size of all pictures of a page | 8 MiB |
| Questions in a file | 9 |

A picture is a PNG, JPEG, WebP or GIF file.
Its path starts at the folder of the question file.
A web address or an SVG file is an error.
An image in the context shows only its text.

A diagram that nitpickrs cannot draw shows as code.
In a flowchart, write 1 edge on each line.

### Several questions

Put the questions one after the other in the file.
Each one starts with its own frontmatter and can have its own `multi: true`.

```markdown
---
ask: Where should we store sessions?
---
- *Redis
- Postgres table
---
ask: Which logins do we need?
multi: true
---
- *Password
- *Passkey
- Single sign-on
```

The page has 1 note and 1 Send button for all questions.
The answers are `q1`, `q2` and so on, in the order of the file.
A question without a selected option gives an empty list.

```json
{"status":"answered","a":{"q1":["redis"],"q2":["password","passkey"],"note":"No single sign-on this year."}}
```

## Review a plan

```sh
nitpickrs review plan.md
```

When you send both notes in the screenshot, the agent receives this JSON on one line.

```json
{"status":"reviewed","notes":[{"at":"h2:Rollout/p1","quote":"Enable Redis on Friday.","note":"Who will monitor the rollout?"},{"at":"h2:Sign in/diagram1/node:C","quote":"Redis","note":"Set a 24-hour expiry on each session."}]}
```

`at` identifies the part of the plan that you commented on.
For example, `h2:Rollout/p1` points to the first paragraph under “Rollout”.
The suffix `diagram1/node:C` points to node C in the first diagram under “Sign in”.

`quote` contains the text you commented on.
For a Mermaid node or a labeled edge, it contains the label.

A timeline period uses its position and time label.
A Gantt task uses its ID.
Give a task an explicit ID to keep its address when you reorder tasks.

```json
{"status":"reviewed","notes":[{"at":"diagram1/node:1:Week 1","quote":"Week 1 Collect feedback","note":"Who collects it?"},{"at":"diagram2/node:plan","quote":"Plan","note":"Allow two days."}]}
```

| Option | Default | Meaning |
|---|---|---|
| `--timeout SECS` | 600 | The countdown in seconds. The page sends your notes shortly before it ends |
| `--idle SECS` | 240 | The page sends your notes and closes after this time without input |

`nitpickrs ask` has `--timeout SECS` with a default of 90 seconds.

Click the time to pause all timers.
Click it again to continue with the same time left.
Typing in the answer or changing a note restarts the countdown.
On an `ask` page with several questions, selecting an option restarts it too.
A round lasts at most 600 seconds or the value of `--timeout`, whichever is longer.
Pauses can last as long as you need and do not count toward this limit.
A separate shell timeout can still stop the command.

If time runs out while you write, the terminal gives you 30 seconds to reopen the page with your text.
Choose Yes to start a new round.
If you choose No or do not respond, the command returns `timeout`.
The review result includes your notes.

## Keep the discussion in the plan

Each review returns only the new notes.
The agent edits the Markdown file between reviews.
The review page never writes to the file.

Put each discussion after the relevant paragraph, list, table or diagram.
Leave a blank line before and after each discussion.
Start the markers and the quote lines in column 1.
Use one line per message.
Keep the icons and translate the names if necessary.

```markdown
Keep logs for ~~7 days~~<!-- nitpickrs:delete --> 3 days.

<!-- nitpickrs:resolved -->
> 💬 You · Keep logs for 3 days.
>
> 🤖 Agent · I changed the retention period.
<!-- /nitpickrs -->

Keep backups for 30 days.

<!-- nitpickrs:open -->
> 💬 You · How much space will the backups need?
<!-- /nitpickrs -->
```

- **🟠 Open** shows the discussion in full.
  When the agent answers the question or makes the change, it changes `open` to `resolved`.
- **🟢 Resolved** shows one line.
  Click the summary to expand or collapse a discussion.
  This changes only the view.
- **Reply** opens a note on the discussion.
  Expand a resolved discussion to see the button.
  In the result, `at` is the address of the discussion, for example `h2:Storage/d1`.
  The agent adds your reply to that discussion and opens it again if necessary.
- **Preview** shows the final plan without discussions and marked deletions.
  Clear the checkbox or press Escape to return to the same notes and draft.

To replace words, put `<!-- nitpickrs:delete -->` immediately after the old words in double tildes.
Keep the deletion on one line.
Put a space and the new words after the marker.
The example gives `Keep logs for 3 days.`
Cleanup also removes the space between the old and new words.
If a marked deletion fills a list item, heading or text line, cleanup removes that line.
Ordinary quotes, author strikethroughs and code examples stay in the plan.

After you accept the plan and the agent resolves all discussions, run this command.

```sh
nitpickrs clean plan.md
```

The command replaces the file in place and prints `{"status":"cleaned"}`.
An open discussion, a resolved discussion without a final reply of the agent, or an invalid review mark stops cleanup.
The file then stays intact.
The command accepts regular files only.
Save a copy before cleanup if you need the history.

## Show the page without a terminal

`--http` is for a program that shows the page itself, for example a plugin of an agent app.
`ask` and `review` have this option.

```sh
nitpickrs ask question.md --http
```

The command serves the page on 127.0.0.1 and prints its address as 1 line on stderr:

```text
nitpickrs: page http://127.0.0.1:<port>/<token>/
```

Open this address in a browser or in a web view.
The JSON on stdout and the exit codes stay the same.

- The token is random, and each run has a new one.
  The server refuses a request with another token or another `Host`, so open the address as it is printed.
- Open the address in only 1 place at a time.
  Each open copy has its own countdown, and the first copy that sends a result ends the command.
  A forgotten copy can end the command while you write in another one.
- The page owns the countdown.
  Only Send, Escape or the end of the time on the open page ends the command.
  If nobody opens the page, or if you close or leave it before that, the page sends nothing.
  The command then waits until the caller stops it.
- A link in a plan opens in a new tab, so the page keeps your notes.
- After the result, the page takes no more input and tells you that you can close it.
- There is no dialog to reopen the page.
  If time runs out, the command returns `timeout` at once, and `review` includes your notes.
- No terminal session gets the status `blocked`.

## Result

| Exit code | Status | Meaning |
|---|---|---|
| 0 | `answered`, `reviewed` | You sent an answer or your notes |
| 0 | `cleaned` | The plan has no review marks left |
| 2 | `dismissed` | You closed the page |
| 4 | `timeout` | No answer in time. `review` adds the notes that you wrote until then |
| 3 | | No session of agterm or ngterm, or with `--http` the server cannot start. The message is on stderr |
| 1 | | An error, for example an input file with the wrong format |

While a page is open in the terminal, the session has the status `blocked`, so the sidebar of the terminal shows that the agent waits for you.

## Development

```sh
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo test
```

The page tests need Node.js.
The live tests open the pages in a real agterm session:

```sh
cargo test \
  --test live \
  -- --ignored
```

[AGENTS.md](AGENTS.md) has the rules for agents that change this repository.
The decisions and the open steps are in [docs/plans](docs/plans/20261209-nitpickrs-mvp.md).

## License

MIT or Apache-2.0, at your option. See `LICENSE-MIT` and `LICENSE-APACHE`.
