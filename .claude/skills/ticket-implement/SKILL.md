---
name: ticket-implement
description: Build a planned ACSRCH ticket - open a branch, run implementer or bug-fixer agents per work package, run the checks, get one review, add the CHANGELOG line, and stop ready to merge. Use when the user asks to implement, build, fix or do a ticket whose plan is confirmed.
---

# Implement a ticket

Argument: a ticket ID whose `plan.md` is `Planned`.

The main session **orchestrates**: it delegates, checks and records. It does not
write feature code, so each agent's work stays reviewable. Asking to implement a
ticket is asking for this skill's commits.

## Steps

1. **Gate.** Read `.acsrch-memory/<id>/plan.md`. If it is not `Planned` with
   confirmed assumptions, stop: use `ticket-plan` first.
2. **Open.** On `main`, working tree clean:
   - set `Status: In Progress` in `TICKETS.md`; commit `[Chore] Open <ID>`;
   - `git switch -c <id>-<short-description>` (lowercase ID);
   - record the base commit sha in `plan.md § Implementation log`.
3. **Build** each work package, in plan order:
   - `Type: Bug` → `bug-fixer` agent. Otherwise → `implementer` agent.
   - Prompt: ticket ID, package name, the **absolute** path of `plan.md` (worktrees do
     not contain local memory), and the user's decisions quoted, not paraphrased.
   - Fresh agent per ticket. Fixes within the ticket go back to the same agent
     (SendMessage).
   - Independent packages may run in parallel only with `isolation: "worktree"`.
     Default: one after another in the main tree.
   - If an agent reports a new assumption: stop, ask the user, send back their words.
4. **Check** after each package. Run `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test` yourself; never trust an
   agent's "tests pass". Green: append the agent's report to `plan.md § Implementation
   log`, then commit `<ID> <what was built>` (`commit` skill). Red: send the failing
   output back to the same agent.
5. **Review.** Spawn one `reviewer` agent with the ticket ID, the absolute `plan.md`
   path and the base sha. Record each finding and its resolution in
   `plan.md § Review`.
   - Must fix: back to the implementer, then step 4.
   - Consider: ask the user.
6. **Record**, on the branch:
   - one or more `CHANGELOG.md` lines under `## [Unreleased]` (style: `release` skill);
   - `docs/ARCHITECTURE.md` if a module, data flow or wrapper changed;
   - `README.md` if usage, setup or configuration changed;
   - `DESIGN.md` if a design decision was made.
   Commit `<ID> Update changelog and docs`.
7. **Report:** what changed, check results (numbers, not adjectives), review findings
   and how each was resolved, anything skipped, and new ideas for `new-ticket` after
   the merge. Stage: awaiting merge. Offer a `handoff`.
8. **Merge**, only when the user says "merge":

```bash
git switch main
git merge --no-ff <branch>
```

   Run `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test` on `main`. Green: run the `release` skill. Never push.

## Limits

- Lean by default: one implementer or bug-fixer, one reviewer. Ask the user before
  more than about 4 agents for one ticket.
- No mutation testing: a test written first, seen failing, then passing is the proof.

## Agents

Defined in `.claude/agents/`: `implementer`, `bug-fixer`, `reviewer`. In a session
started before those files existed, spawn a `general-purpose` agent (with the model in
the agent's frontmatter) whose prompt begins: "Act as the `<name>` agent: read
`.claude/agents/<name>.md` (ignore its frontmatter) and follow it exactly".
