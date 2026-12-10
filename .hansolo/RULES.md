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

(none yet)
