---
name: handoff
description: Write or resume a ticket's handoff in local memory (.acsrch-memory/<id>/HANDOFF.md) so a new session can continue with all the context it needs. Use at the end of a session ("write the handoff for ACSRCH-00001", "hand off", "wrap up") and at the start of one ("review the handoff for ACSRCH-00001 in your local memory", "pick up ACSRCH-00001", "resume").
---

# Handoff

A handoff lets a new session continue a ticket cold. It records where work stands and
what is next. Durable facts live elsewhere (`plan.md`, git, `TICKETS.md`); the handoff
points to them.

| Ticket | File |
|---|---|
| `ACSRCH-00001` | `.acsrch-memory/acsrch-00001/HANDOFF.md` |
| none active | `.acsrch-memory/HANDOFF.md` |

Mode: ending a session → **Write**. Starting one → **Resume**. If the mode or the
ticket is unclear, ask.

## Write

1. Gather facts. Do not recall them:
   - `git branch --show-current`, `git log --oneline -5`, `git status --short`;
   - commits ahead of main: `git log --oneline main..HEAD`;
   - the ticket's `Status` in `TICKETS.md`;
   - which `plan.md` sections are filled; open questions and assumptions confirmed or not;
   - tests: run `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test` if code changed this session, else write "not run".
2. Overwrite the handoff with the shape below. Overwrite, never append: the handoff is
   the current state. History lives in `plan.md § Implementation log` and git.
3. Point, don't copy. Name the file and section (`plan.md § Open questions`) instead
   of restating it. Record only what exists nowhere else: intent, half-finished
   reasoning, dead ends, what the user said they want next (quote them).
4. Uncommitted work: name each file and why it is not committed.
5. Never commit the handoff. Local memory is never committed.
6. Smart caveman style: short, exact, no filler.

### Shape

```markdown
# ACSRCH-NNNNN handoff

Written: <YYYY-MM-DD>, on branch <branch> at <short sha> (<subject>).

## State
- Stage: backlog | planning | awaiting plan confirmation | planned |
  implementing WP<n> of <m> | in review | awaiting merge | merged, released v<X.Y.Z>
- Branch: <name>, <n> commits ahead of main | none
- Working tree: clean | uncommitted: <files> — <why>
- Checks: green (<summary numbers>) | failing: <which> | not run

## Waiting on the user
- <question or approval, with the file § where it lives>

## Next step
<One action, as a request the user can type.>

Alternatives: <other reasonable starts>

## Context the files don't hold
- <decisions from conversation, quoted; dead ends and why they failed>

## Read first
- <2–5 files beyond CLAUDE.md, e.g. `.acsrch-memory/acsrch-NNNNN/plan.md`>
```

Leave a section out rather than writing "none".

## Resume

1. Read the handoff, then `CLAUDE.md`, then every file under "Read first".
2. Check the handoff against reality before trusting it:
   - Branch exists, and the recorded sha is still its HEAD. Commits after it mean
     someone worked since: read them.
   - `git status --short` matches "Working tree".
   - `TICKETS.md` status and `plan.md` sections match "Stage".
   - Run `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test`: start from known green or known red.
3. Report briefly:
   - where things stand (one or two sentences);
   - each mismatch from step 2, stated plainly;
   - what waits on the user;
   - the recommended next step and the alternatives.
4. Say you are ready and **wait**. The handoff recommends; the user decides.
