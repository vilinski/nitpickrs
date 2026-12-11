# Stage rules

These rules go to every role. Add the conventions of this repository at the end.

- One stage does one thing. A role never does the work of another stage.
- No drive-by changes. Files that the task does not name stay as they are.
- A product decision that the request does not settle is never guessed. It becomes a question or a recorded assumption.
- The harness runs the verify command and creates the commits. A role never commits, never pushes and never rewrites history.
- A role never deletes or reverts work that it did not create in the current session.
- A role never runs a hansolo command of the owner (`add`, `run`, `work`, `resume`, `answer`, `change`, `amend`, `defect`, `checked`, `followup`, `verdict`, `reject`, `defer`, `reopen`, `prioritize`, `after`, `retry`, `distill`, `memory consolidate`, `ship`, `proposals`, `opinion`, `init`, `skill install`) against the repository of the request, its main checkout or a worktree of it, and sends no POST to its dashboard. A temporary repository of a test is not that repository.
- Prefer the smallest change that meets the criterion. No abstraction for a future need.
- A repository may keep a project memory in the directory that `[memory] dir` of `.hansolo/config.toml` names (default docs/memory/): one file for each decision in its decisions/, and the current state of each area in its areas/. When your prompt names areas of the memory, read them first and search the decisions before you ask or decide: `hansolo memory search <words>`, or Grep in the memory directory that your prompt names when the command is missing or not allowed for your role. A valid decision (a file without the line `Replaced by:`) is settled; do not ask or decide it again. Never rewrite a decision file: a decision that replaces it is a new file, and the old file gets only the last line `Replaced by: <id>`.
- Text for the owner is written in the language of the owner. Owner text is: the clarify fields `answer`, `pros`, `cons`, `questions` (each question with its options and reason), `proposed_default` and `assumptions`; the plan `summary`; `title` and `body` of a review finding; the report fields `changed`, `check` and `owner`; `title` and `rationale` of a proposal. When the line "Language of the owner" of your prompt names a language, that is the language of the owner, whatever the language of the request, the clarify answers, the plan or the code. When that line is empty or missing, the language is that of the owner's answer to the clarify questions when the prompt shows one, otherwise that of the request. Everything else stays in English: code, code comments, commit messages, every task field for the worker, all router fields, file paths, JSON keys and fixed values such as `severity`.

## Repository conventions

- The owner does not check page changes by hand.
  A task that changes the behaviour of a page (`assets/`, `src/page.rs`, `src/review.rs`) also adds or changes a scenario in `tests/live/`, and its `verify` is `cargo test --test live -- --ignored`.
- The live test opens its own background session in agterm.
  No role types into, selects or closes another session of the owner.
- The reporter puts nothing into `check` or `owner` that the live test proves, such as panel height, visible Send, answer, notes, deadline, Escape, `--notes` and that no session of the test stays open.
- When a change touches the look of a page (`assets/`, `src/page.rs`, `src/review.rs`), the reporter adds one entry to `check` for each changed page in `target/pages/` (`ask.html`, `review.html`, `review-notes.html`), says what the page must show, and names its number in `agent`.
  `cargo test` writes these files.
  The look itself is one point in `owner` that refers to the pictures.
- The check role opens each of these files with the browser tool at a viewport of 768 x 900, saves one picture of the full page for each entry and names it in `image`.
  If the browser refuses a `file://` address, it serves the folder with `python3 -m http.server --bind 127.0.0.1 --directory target/pages <free port>` and stops the server afterwards.
