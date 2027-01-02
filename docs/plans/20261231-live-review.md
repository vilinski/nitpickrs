# Live review: a conversation on the open page

Status: all steps are done (2027-01-02). The release is open: see "Order of the release".
Branches: `live-review` here and in `bb-plugins`, `feat/nitpickrs-live-review` in `vilinski/skills`.
Base: nitpickrs 0.5.0 (`master` at `e59dfdc`), plugin nitpickrs 0.4.0 in `vilinski/skills`.

## What the owner said

The owner tested the review page of 0.5.0 with a sample plan and wrote these notes (translated from Russian):

- "It looks strange. I would remove the Reply button, and all the other buttons too. Just add a line (an input field) below the conversation, and commit with Enter or Shift+Enter."
- "I want to see at once what I entered, and the changes must happen right there."
- "Annotations directly below the diagram or the line that they belong to, not at the bottom."

Then the owner selected "Live conversation: the agent answers while the page is open" over "Show my text at once, the agent answers after the review".
The option named the cost: a local server, a new command that waits for notes, and a change of the skill.

## Behavior

1. Each discussion ends with an input field. There are no Reply, Add note and Cancel buttons.
2. A click on a block, a diagram node or a text selection opens the same field directly below that block or diagram.
3. Enter commits the message. Shift+Enter starts a new line. This is my reading of "Enter or Shift+Enter": tell the owner.
4. The message shows at once in its place as a message of the user. The list of notes at the bottom goes away.
5. The agent gets the message while the page is open, edits the plan, and the page shows the new plan without a reload by hand.
6. An update keeps the scroll position, the focus, the expanded discussions and text that the user has not committed.

## Facts from the code

- The page of agterm ends with its first submit: `agtermctl session overlay submit` and `result --page` give 1 outcome. So the bridge of `--html` cannot carry a conversation.
- `src/presenter/http.rs` serves 1 fixed page on 127.0.0.1 with a random token, checks `Host` and accepts 1 result. A later POST gets 409.
- `agtermctl session overlay open --url URL --js --chromeless` shows a page of 127.0.0.1 without the strip of agterm. The overlay of the same options in ngterm is not checked.
- `src/flow.rs` closes the overlay after the first submit.
- `assets/review.js` holds the notes only in the page. The queue is `#queue`, the field is `#card`.
- The page has an idle limit (240 s) and a countdown (600 s). Both need a new rule while the agent works.
- The limits of the page size are in `tests/review_page.rs` (24 500 bytes for its styles and scripts before the build, almost full). Removing the buttons and the list frees space.

## Proposal, to check before the build

- `review` with a live mode keeps a server process and the overlay. A second command blocks until there are new messages, prints them as 1 line of JSON and ends. A coding agent learns about a background command mostly when it ends, so 1 process that prints many lines fits worse.
- Only the agent writes the plan. The page shows a message as pending until the plan contains it. This avoids 2 writers of 1 file.
- The server watches the plan and sends the page the new content. An invalid plan, for example a half-written discussion, keeps the last valid content.
- Messages stay in the server until the agent takes them, so nothing is lost while the agent works.
- The end of the review needs 1 visible way for the user to approve. Escape closes without approval, as today.

## Protocol (draft of 2026-12-31)

This part replaces the proposal above where they differ.

### The command

The agent runs 1 command again and again: `nitpickrs review FILE`.

1. The first call starts the server as a separate process, opens the overlay and waits.
2. The call ends when the user commits messages. The page stays open.
3. The agent edits `FILE` and runs the same command. This call finds the running server and waits for the next messages.
4. The last call ends when the user approves or closes the page. Then the server ends too.

The reason for 1 command: the `ExitPlanMode` hook must end to give the notes to the agent, so the server must outlive the call in any case.
A shell limit can stop a call. The messages stay in the server, and the next call returns them.

### The output

| Exit code | Output | Meaning |
|---|---|---|
| 0 | `{"status":"noted","notes":[{"at":"h2:Storage/d1","quote":"...","note":"..."}]}` | New messages. The page is open. Edit the plan and run the command again. |
| 0 | `{"status":"reviewed","notes":[]}` | The user approved. The page is closed. |
| 2 | `{"status":"dismissed"}` | The user closed the page without approval. `notes` holds messages that the agent did not get, if there are any. |
| 1, 3 | message on stderr | As today. |

The fields of a note are the same as today. A repeated note also has `"again": true`.

### The server

- It listens on 127.0.0.1 with a random port. The page and the command have different tokens, so the page cannot act as the agent.
- A file in a folder that only the user can read holds the address, the token of the command and the process id. The key is the full path of the plan and the terminal session.
- It keeps a version number of the plan. The page asks for the next version with a request that stays open (long poll).
- It reads `FILE` again after each change. If a review mark is not valid, the page keeps the last valid version.
  If the mark is still not valid at the next call, that call ends with exit code 1 and the line number, and the page stays open.
- It changes the address of each waiting message when a new version moves its block. It compares the type and the text of the block, first in the same section.
  If the block is gone, the message keeps its old address and its quote.
- Only 1 call can wait for a plan. A second call ends with exit code 1.

### The life of a message

1. **Sent**: the page shows the message in its place, and the server has it.
2. **Taken**: a call printed the message. This does not prove that the agent read it.
3. **In the plan**: the new version contains the message. Only this confirms the message, and the page then shows the text of the plan only.

The next call returns each taken message that is not in the plan again, with `"again": true`.
So a stopped call or a restarted agent loses nothing, and the agent needs no cursor.
The server compares the text of the messages and ignores differences in white space.
If the message is still not in the plan after the second time, the page keeps it with a warning, and the server does not return it again.

### The line about the agent

The page shows 1 line about the agent:

| Line | When |
|---|---|
| The agent waits for your messages | A call waits. |
| The agent works | The agent took messages, and the last call ended less than 2 minutes ago. |
| The agent is silent | No call waits for more than 2 minutes. The messages stay in the server. |

### The end

- Approval is possible only without waiting messages and open discussions, because `clean` refuses open discussions.
- Escape in a field closes the field. Escape without a field closes the page without approval.
  If a text is not committed or the agent did not take a message, the page asks for a second Escape.
- If the terminal closes the page, the server ends and the waiting call returns `dismissed`.

### What comes from folio

[folio](https://github.com/bobuk/folio) (read at `1c7476b`) solves a similar task with its own native window.

- Taken: a printed message is not a confirmed message, unfinished work comes again with `again`, and 1 line says whether the agent listens. The limit of 2 minutes is also from there.
- Not taken: its window and the commands share files, so it needs no server. Our page runs in a web view and needs one.
- Not taken: separate commands for the agent, such as `working`, `answer` and `revise`. Our agent edits the Markdown file itself.
- Possible later: `folio review` prints 1 line for each event under the Monitor tool of Claude Code. Agents without this tool call `folio wait` in a loop, which is close to our 1 command.

### Results of the round trip (2026-12-31, agterm, background session)

A throwaway server and page outside the repository used the markup of nitpickrs 0.5.0. A script on the page played the user.

| Check | Result |
|---|---|
| Message, waiting call, edit of the file, update of the open page, approval | Works. The last call returned `reviewed`, and the server and the overlay closed. |
| The server survives the end of the call | Works in Claude Code. The server started in its own process session. |
| `session overlay result --page ID` for a page of `--url` | Works: `pending`, then `dismissed` after `session overlay close`. The waiting call returned `dismissed`. |
| A plan with a missing end marker | The page kept the last valid version. |
| Focus, cursor, text in another field, expanded discussions | Kept after the update. |
| Scroll position | The visible block moved by 1 point. The page corrected the scroll for new text above it. |

Rules that the round trip added:

- Each call reads the plan first, and only then decides which messages come again. Without this rule, a call right after an edit returned a finished message again.
- The server sets the result before it closes the overlay. The terminal reports `dismissed` for that close too.
- An update must not replace a field in which the user types. The trial replaced all nodes and restored the state, which can break the input of an input method.
- Approve with uncommitted text in a field must not lose the text. The page shows the field and does not approve.

### Results of the build (2027-01-01)

Rules that the build added:

- The server shows a new text only after it read the same text 2 times. A program that writes a file can empty it first, and the page then lost all blocks for a moment.
- The comparison of old and new blocks ignores the addresses. 1 new paragraph changes the addresses of all later blocks.
- The page scrolls only when the place moved by 1 point or more. With a page zoom, even a scroll by 0 rounds the position, and the page crept.
- A message that the agent lost 2 times does not stop the approval. Otherwise the user could never approve.
- After the end of the review, the server keeps the result for 10 minutes for the next call.
  If the user approved and the agent then changed the plan, the next call opens a new page: the approval was for another text.
- `dismissed` also returns the messages that the agent got but did not write into the plan, with `"again": true`.
- The panel has a fixed height of 80% of the session. The page of a URL has no bridge to the terminal, so it cannot change its size.
- `--timeout` and `--idle` without `--http` are a usage error (exit code 1). Step 5 removes them from `review`. Check the skill and the hook for them in step 7.

### Results of the review (2027-01-01)

revrs with the comprehensive profile found 7 major and 19 minor defects in the live review.
3 minor findings are about `--timeout`, `--idle` and the help of `review --http`. They stay open, because step 5 removes this code. All others are fixed.
4 more rounds with the profile `final` checked the fixes and found 19 more defects. They are fixed too.
No round reviewed the fixes of the last round: the time of the comparison, lines that 2 messages share, and an approval that is taken back during its delivery. Each has a test.
The review of step 5 covers this code again.

Rules that the review added:

- The server keeps a lock on its file, and the system removes the lock at the end of the process. So a call never sends the token to another program that got the port of a dead server.
- 1 call at a time looks for a server or starts one. 2 first calls start 1 server.
- A call prints its output and then confirms the reply with 1 byte. Without it, the server acts as if the call did not get the messages or the end of the review.
- A new call waits up to 2 seconds for the end of the last call, because the server sees a stopped call late.
- The terminal gets an address that works for 1 request only, and the server sends the page to its real address.
  Other users of the computer can see the arguments of the terminal command.
  A second request for this address ends the review with `dismissed` and a warning, because somebody else can have the page.
  Another user who is faster than the web view can still act as the user until this second request, which takes some milliseconds.
  The second request also takes back an approval that no call got.
  For step 5: each call that prints the address of the page needs a new address of this kind.
- The page sends the version of the plan with each message. The server refuses a message for an older version, and the page sends it again with the new address.
- Approval also compares the file with the shown text. The agent can change the file just before the click.
- Approval also needs a reply of the agent at the end of each resolved discussion, because `clean` refuses such a discussion.
- A page that is still open after `dismissed` can send messages until a call gets this result. After that, the server refuses them.
- The comparison of a long message with the plan visits each line 1 time. Before, its time doubled with each line, and the server could hang.
- Each line of the plan confirms only 1 message. So the first line of a long message does not confirm a short one.
- Of several messages with the same text, the plan confirms the one that is nearest to the new discussion.
- An update gives an old block to the new block with the most equal words, at least half of them. So a started text stays with its discussion or paragraph.
  If the block is gone, the text moves to another block and keeps its quote.
- The limit for the styles and scripts of the live page was 35 000 bytes here. Step 5 made it 33 000.
- If the terminal does not answer 5 times, the call returns `dismissed` with the messages and writes the reason to stderr.

The old live tests of the queue, the countdown and the idle time in the terminal are gone, because this page is only for `--http` now.
Step 5 removed the page and its tests.

### Results of step 5 (2027-01-01)

`review --http` has the same page, the same JSON and the same server as the review in the terminal. The old page is gone.

Rules that the build added:

- Each call asks the server for a new address and prints it. Each address works for 1 request, and a second request for it ends the review.
  An older address that nobody opened still works.
- After a second request for an address, nobody can use the page: the server answers each request of it with 410.
  Messages that came before stay in the review, and the next call returns them with `dismissed`.
- A message that the server refuses because the review is over stays on the page with the words "Not sent".
- The plan confirms a message only after a call got it. Before that, the agent wrote the same text on its own.
- A call checks the lock of the server again after it connected, so the token goes to no other program.
- A call prints no address when the review is over, because there is no page to open.
  If the approval was for another text, the call starts a new review and prints its address.
- The server learns from the long poll that the page closed. An open page always has 1 request for the next change.
  If this request breaks off and no new one comes in 5 seconds, the review ends with `dismissed`. A reload of the page takes less time.
  If the request got its reply and no new one comes, the limit is 10 minutes, because a browser can stop a page in the background.
  With 2 open pages, each one has its own limit.
- If nobody opens the page and no call waits for 10 minutes, the server ends. The next call starts a new review.
- The page gets the end of the review from the server. So a second open page also stops.
- The styles and scripts of the page have at most 33 000 bytes.
- The key is the path of the plan only: `review --http` in a terminal session and outside of it finds the same review.

Checked with a real web view: a background session of agterm showed the printed address as a caller does.
The page stayed open for 9 seconds without an end of the review. After the page closed, the call returned `dismissed` in 5.5 seconds.

For step 6:

- Each call prints another address, so "open each URL 1 time" is not enough: the plugin must open an address only if its page for this plan is not open.
- A view that loads its first address again, for example a frame that the app builds again, ends the review. The plugin must use a new address for it.

### Results of the review of step 5 (2027-01-01)

revrs with the comprehensive profile found 1 major and 11 minor defects. All are fixed.
The major one: after a second request for an address, somebody else could still use the page until a call got the end of the review.
A second round with the profile `final` confirmed the fixes and found 3 minor defects. 1 is fixed. 2 are open, and both need 2 open pages of 1 plan:

- The server does not know which page a request is from. If 1 page is stopped in the background and the connection of the other one breaks and comes back, the time limit of the stopped page is lost.
  Then the review can end 5 seconds after the other page closes. The fix is an id for each page in its requests.
- A second page that has no request at the moment when the server ends shows "No connection" and not "The review is over". The fix is a server that answers for some more time.

### Results of step 6 (2027-01-01)

The bb plugin has the live review. It is in the worktree `.claude/worktrees/live-review` of `bb-plugins`.

Rules that the build added:

- The plugin server remembers the open page of each plan by the origin of its address. A new origin means a new review, so its page opens.
- Each address goes to 1 window of bb only. The window confirms that it opened the page, and gets the address again until then.
- The plan is the real path of the file on its machine, so a symlink does not open a second page.
- The host stops the program after 29 minutes. The tool result then tells the agent to call the tool again.
- `dismissed` is a normal tool result, not an error. Else an agent could try again at once.
- The plugin removes the address of the page from the error text: an agent that opens it can end the review.
- The owner asked for it: bb closes the tab after the approval, after `dismissed` and after the end of a question.
  If the review ended with a warning, the tab stays open, because it can have text that was not sent.

Checked in an isolated copy of bb 0.52 with a scripted model: message, edit, update, approval, closed tab, and a question.
A reload of the window and 25 seconds in another thread did not end the review: bb keeps the address after the redirect.

revrs (comprehensive, then final) found 1 major and 10 minor defects. 10 are fixed. 1 minor is open:
if the window reloads in the moment between the reply of the server and the opening, the page opens only at the next call.
No round reviewed the last 2 fixes: the second address of the same plan, and the repeated confirmation.

### Results of step 7 (2027-01-02)

The README, its picture of the review page, the skill and the `ExitPlanMode` hook follow the live review.

Rules that the build added:

- The hook reviews the plan file of Claude Code (`planFilePath` in the input of the hook), not a copy in a temporary folder.
  Claude edits this file, so the open page shows each edit. Without this path, the hook does nothing.
- The old hook passed `--timeout`. With the live review this is a usage error, and the old hook then shows no page and no message.
  So nitpickrs and the plugin must be released together.
- If the review ends without approval or fails, the hook returns `ask`. Without it, Claude Code in auto mode approves the plan by itself.
- `dismissed` with messages stops the tool call, so Claude gets the messages. The page then opens again at the next `ExitPlanMode`.
- The line of a message in the plan must have only the words of the user after the name.
  The old skill told the agent to add the label of a diagram node. With a label in front of the words, the server returned the message again.
  Now the agent names the node in its reply.
- While the page of the hook is open, Claude only edits the plan file. The skill told it to run `nitpickrs --version` first.
  In plan mode, Claude Code asks for permission to run it, and the page hid this question. The first trial of the owner stopped there.
- Claude Code stops a hook together with all its descendants. This killed the server, and the page lost its connection.
  Now a short process starts the server and ends, so the server is not in the process tree of the agent. A test kills this tree.
- In code mode, a script of Claude stops after 10 minutes, also while `ExitPlanMode` waits for the hook.
  So the hook ends after 8 minutes there, and Claude calls again. Each such call costs 1 model call.
  The hook knows such a call by its id, which starts with `repl_`. This is not documented.
- The hook has a limit of 1 day, because the page has no countdown.

Checked with Claude Code 2.1.358 in a background session of agterm, with a script on the page as the user:
message, edit of the plan, update of the open page, approval, and a page that closed without approval.
The server survived the end of the hook. A page without any input stayed open for 40 seconds.

revrs (profile `focused`) found 5 minor defects in the texts and the hook. All are fixed. No round reviewed these fixes.

A second round of revrs (profile `focused`) checked the fixes after the trial of the owner and found 8 minor defects. 7 are fixed, no round reviewed them.
1 is open: if another call already waits for the plan, the hook returns `ask`, and the open page can hide this question.

### Order of the release

1. Release nitpickrs 0.6.0. Change the version in `Cargo.toml` and the tag in the install command of the README.
2. Merge the skill, which names version 0.6.0, and the release pull request of its plugin.
3. Merge the bb plugin.

Until step 2, the installed plugin 0.4.0 does not work with nitpickrs 0.6.0. Do both on the same day.

### Not checked yet

- The process of the server survives the end of the call in Codex.
- Real key presses in a selected session. The session of the trial was in the background, and its keys came from a script.
- The same overlay options in ngterm. `ngtermctl` is not installed on this Mac.

## Decisions of the owner (2026-12-31)

- The agent repeats 1 command. There is no second command for waiting.
- `review` is always live. There is no `--live` flag, and the old mode with 1 submit goes away in the terminal.
- No compatibility (2027-01-01): `review --http` is live too, with the same page and the same JSON. The old review page and its code go away.
  The bb plugin changes to the live review. Callers of the old JSON get no support.
- The user approves with the button Approve in the top bar or with Cmd+Enter. The bar at the bottom goes away.
- The live page has no countdown and no idle limit. `review` loses `--timeout` and `--idle`, also with `--http`. `ask` keeps `--timeout`.
- Enter commits a message. Shift+Enter starts a new line.

## Order

1. Done: write the protocol and ask the open decisions.
2. Done: try 1 round trip in agterm first: message, waiting command, edit of the file, update of the open page.
3. Done: build the server and the command, then the page, then the live tests. See "Results of the build".
4. Done: run revrs with the comprehensive profile: the change adds a long-lived local server. See "Results of the review".
5. Done: make `review --http` live and remove the old review page. See "Results of step 5":
   - Remove `assets/review.js`, `flow::review`, `parse_review`, `--timeout` and `--idle` of `review`, and their tests. Keep what `ask` and the live page use.
   - Without a terminal, the key of the server is the path of the plan only.
   - Each call prints `nitpickrs: page <url>` on stderr, also when the server already runs. So the caller can open a page that it missed.
   - No terminal reports that the page closed. Decide how the server learns it, for example from the missing long poll of the page.
   - Run revrs again for this part.
6. Done: change the bb plugin in `~/Projects/github/bb-plugins/plugins/nitpickrs`. See "Results of step 6":
   - `nitpickrs_review` has only `file`. Remove `timeout`, `idle` and `notes`.
   - The tool returns at `noted`, `reviewed` or `dismissed`. Its description tells the agent to edit the plan and to call the tool again after `noted`.
   - The page stays open between the calls. The plugin opens each URL only 1 time.
   - bb stops a host call after 30 minutes. End the wait before that and tell the agent to call the tool again. The messages stay in the server.
7. Done: update the README, the skill and the `ExitPlanMode` hook. See "Results of step 7". Release only when the owner says so.
