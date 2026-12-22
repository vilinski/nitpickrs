HTTP presenter: `--http` serves the page on localhost

Add a second presenter behind the `Presenter` trait (src/presenter.rs): a local HTTP server. A bb plugin (a later Ticket in the repository bb-plugins) uses it, because bb does not run inside agterm or ngterm. Read step 6 of docs/plans/20261209-nitpickrs-mvp.md first.

Contract that the plugin relies on:
- `ask` and `review` get the flag `--http`. With the flag the program needs no terminal session. Without the flag nothing changes.
- When the page is ready, stderr gets exactly one line `nitpickrs: page <url>`, where <url> is `http://127.0.0.1:<port>/<token>/`. The line is flushed at once.
- stdout, the JSON field names and the exit codes stay as they are (0 answered or reviewed, 2 dismissed, 4 timeout, 1 failed, 3 unavailable, for example when the server cannot listen).

Design:
- The server listens on 127.0.0.1 only. It uses a random token in the path, rejects a wrong token and a `Host` header that is not its own address, and limits the size of a request body. Prefer the standard library over a new server crate.
- It serves the same page HTML as the terminal path. A POST under the token path delivers the submitted value or the dismiss. The reply to the POST is sent before the program ends.
- assets/bridge.js gets a third bridge beside `window.agterm` and `window.ngterm`, used when neither exists and the page has an http address: submit and close become POSTs, `tree` and `resize` do nothing. Do not change the look of a page (docs/design/review-page.html). Update the golden page.
- Page size limits: the review page assets are 23,427 bytes now and the limit in tests/review_page.rs (`size <= 23_500`) leaves no room for the new bridge. Raise this one limit to `24_500` and add a comment that says it is for the HTTP bridge. Keep the bridge small so that it fits. The limit of the ask page in tests/page.rs (15,000) stays.
- In HTTP mode there is no native dialog: `ask_again` returns false, so a timeout ends the run. `review` still returns its captured notes. `signal_waiting` and `clear_waiting` do nothing. State this in README.md together with the flag.
- The page owns the countdown, so a page that nobody opens waits until the caller stops the program. State this in README.md too.
- Update the plan file: the open question (does bb need an HTTP presenter) is answered with yes.

Criteria (tests in the new file tests/http.rs, with these exact names; they run the real binary without AGTERM_* and NGTERM_* variables, or the real bridge.js in Node.js):
- `http_ask_prints_the_same_json_as_the_terminal`: a POSTed answer gives the same stdout line and exit code 0 as the terminal path gives for that value.
- `http_review_returns_the_posted_notes`
- `http_dismiss_exits_2`
- `http_timeout_exits_4`
- `http_rejects_a_wrong_token_and_host`
- `http_serves_the_page_at_the_stderr_url`
- `http_page_bridge_posts_submit_and_close`
- cargo fmt, clippy and all tests pass, and the live tests with agterm pass (both terminals keep working as now). A Rust file keeps at most 500 lines: put the server into its own module.

## Files

- `src/presenter.rs`
- `src/presenter/http.rs`
- `src/main.rs`
- `src/lib.rs`
- `assets/bridge.js`
- `tests/http.rs`
- `tests/review_page.rs`
- `tests/golden/ask.html`
- `README.md`
- `docs/plans/20261209-nitpickrs-mvp.md`