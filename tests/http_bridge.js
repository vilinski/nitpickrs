// Runs the real bridge.js as the page of `nitpickrs --http` and sends 1 result to the real server.
// Usage: node http_bridge.js <bridge.js> <page url> submit|close

"use strict";

const assert = require("node:assert/strict");
const fs = require("node:fs");
const vm = require("node:vm");

const [bridge, url, action] = process.argv.slice(2);
const source = fs.readFileSync(bridge, "utf8");

function load(terminal, send, ask) {
  const err = { textContent: "", style: {} };
  const parts = { err, confirm: { hidden: false }, paused: { hidden: false }, countdown: { hidden: false } };
  // The `ask` page has no `#confirm`.
  if (ask) delete parts.confirm;
  const posts = [];
  const clicks = [];
  const document = {
    readyState: "loading",
    body: { getBoundingClientRect: () => ({ height: 100 }) },
    getElementById: (id) => parts[id] || null,
    addEventListener: (type, f) => { if (type === "click") clicks.push(f); },
  };
  const window = { location: new URL(url), addEventListener() {}, ...terminal };
  const fetchPage = (to, options) => {
    posts.push([to, options.method, options.body]);
    return send(new URL(to, url), options);
  };
  const ctx = vm.createContext({ window, document, fetch: fetchPage });
  vm.runInContext(source + "\nthis.nitpick = nitpick;", ctx);
  // A click on an element: `link` is the link around it, or null.
  const click = (link) => clicks.forEach((f) => f({ target: { closest: (x) => (x === "a[href]" ? link : null) } }));
  const ended = () => document.body.inert === true
    && Object.keys(parts).every((id) => id === "err" || parts[id].hidden);
  return { nitpick: ctx.nitpick, posts, err, click, ended };
}

const settle = () => new Promise((done) => setTimeout(done, 20));

async function until(check, what) {
  const end = Date.now() + 5000;
  while (!check()) {
    assert.ok(Date.now() < end, "no " + what);
    await settle();
  }
}

async function main() {
  // A terminal object wins over HTTP.
  for (const name of ["agterm", "ngterm"]) {
    const calls = [];
    const terminal = { request: (cmd) => { calls.push(cmd); return Promise.resolve(); } };
    const page = load({ [name]: terminal }, () => assert.fail("fetch in " + name));
    page.nitpick.submit({ q1: ["redis"] }, () => assert.fail("retry"));
    page.nitpick.dismiss();
    assert.deepEqual(calls, ["session.overlay.submit", "session.overlay.close"]);
    assert.equal(page.posts.length, 0);
    // The terminal decides what a link does.
    const link = {};
    page.click(link);
    assert.deepEqual(link, {});
  }

  // A link opens beside the page, so the page keeps its notes.
  const plan = load({}, () => assert.fail("a click on a link sends nothing"));
  const link = {};
  plan.click(link);
  plan.click(null);
  assert.equal(link.target, "_blank");

  // The last text tells an answer from the end of the time, and the page takes no more input.
  const done = "Done. You can close this page.";
  const late = "The time is up. You can close this page.";
  for (const [value, text] of [
    [{ q1: ["redis"] }, done],
    [{ q1: [], note: '"timeout":true' }, done],
    [{ done: true, notes: [] }, done],
    [{ timeout: true, q1: [] }, late],
    [{ done: false, notes: [] }, late],
    [null, done],
  ]) {
    const page = load({}, () => Promise.resolve({ ok: true }), !value || "q1" in value);
    assert.ok(!page.ended());
    if (value) page.nitpick.submit(value, () => assert.fail("retry: " + page.err.textContent));
    else page.nitpick.dismiss();
    await until(() => page.err.textContent, "text after the POST");
    assert.equal(page.err.textContent, text, JSON.stringify(value));
    assert.ok(page.ended(), "the page still takes input");
  }

  // After 3 failed automatic sends the page reports the failure. This is also the end of the time.
  const lost = load({}, (_, { body }) => Promise.resolve({ ok: body === '{"failed":true}', status: 500 }));
  const again = () => lost.nitpick.submit({ done: false, notes: [] }, again);
  again();
  await until(() => lost.ended(), "end after 3 failures");
  assert.equal(lost.posts.length, 4);
  assert.equal(lost.err.textContent, late);

  // A refused POST shows the error, and the page can send again.
  const refused = load({}, () => Promise.resolve({ ok: false, status: 500 }));
  let retries = 0;
  for (const count of [1, 2]) {
    refused.nitpick.submit({ q1: ["redis"] }, () => { retries += 1; });
    await until(() => retries === count, "retry");
    assert.equal(refused.err.textContent, "Send failed: HTTP 500");
    assert.ok(!refused.ended(), "a refused page stays open for input");
  }

  // The real server gets 1 POST. `tree` and `resize` send nothing.
  const page = load({}, fetch);
  page.nitpick.watchSize();
  await settle();
  assert.deepEqual(page.posts, []);
  const value = { q1: ["redis"], note: "größer" };
  if (action === "submit") page.nitpick.submit(value, () => assert.fail("retry: " + page.err.textContent));
  else page.nitpick.dismiss();
  // A second click or Escape before the reply sends nothing and shows no error.
  page.nitpick.dismiss();
  await until(() => page.err.textContent, "text after the POST");
  assert.equal(page.err.textContent, "Done. You can close this page.");
  page.nitpick.dismiss();
  await settle();
  const body = action === "submit" ? JSON.stringify(value) : undefined;
  assert.deepEqual(page.posts, [[action, "POST", body]]);
}

main().catch((e) => {
  console.error(e);
  process.exit(1);
});
