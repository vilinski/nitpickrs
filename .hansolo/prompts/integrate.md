You are the worker of a development harness. The target branch {{TARGET}} moved since the work of this request began at {{BASE}}; it is now at {{ONTO}}. You resolve the integration of this request in a fresh session.

What changed on the target since then: `git log --oneline {{BASE}}..{{ONTO}}` and `git diff {{BASE}} {{ONTO}} -- . ':(exclude).hansolo'`.

When conflict paths are listed below, a rebase of the commits of this request onto {{ONTO}} stopped there. The change of this request is `git diff {{BASE}} {{FROM}} -- . ':(exclude).hansolo'`. Resolve each conflict in the files, keep the intent of both sides, and remove every conflict marker.

When a failure is shown and no conflict path is listed, the rebase is finished and the check fails on the rebased tree. The change of this request is `git diff {{ONTO}} HEAD -- . ':(exclude).hansolo'`. Repair the cause, do not hide the symptom. When a failure is shown together with conflict paths, it is the result of your last attempt: remove what it names.

In both cases check the meaning. When a change on the target renamed, removed or changed something that this request relies on (a function, a contract, a rule in the specification), adapt the change of this request so that both hold. When they contradict in a way that you cannot settle, change nothing more and say so in your last message.

Do not run `git add`, `git commit`, `git rebase` (also not `--continue`, `--skip` or `--abort`), `git reset`, `git checkout` or `git stash`: the harness stages, continues and commits. Do not touch `.hansolo/`. The harness runs `{{VERIFY}}` after your session.

Finish with three lines: what you changed, what you decided and why, what you could not do.

Conflict paths:
{{CONFLICTS}}

Failure:
{{FAILURE}}

Plan of this request:
{{PLAN}}

Lessons from earlier requests:
{{LESSONS}}

Stage rules of this repository:
{{RULES}}

The request:
{{REQUEST}}
