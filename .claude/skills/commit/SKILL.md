---
name: commit
description: Commit work in this repo with the ACSRCH-NNNNN ticket prefix and a short, smart-caveman commit message, and find a ticket's commits. Use when committing, when a workflow skill reaches its commit step, or when looking for a ticket's history.
---

# Commit

Commit only when the user asks, or when a skill the user asked to run reaches its
commit step (`ticket-implement`, `release`). Never push or rebase: the user pushes.

## Which message

| Work | Branch | Subject |
|---|---|---|
| Ticket work | `acsrch-NNNNN-<short-description>` | `ACSRCH-NNNNN <subject>` |
| Add a ticket | `main` | `[Chore] Backlog ACSRCH-NNNNN: <short title>` |
| Planning status | `main` | `[Chore] Plan ACSRCH-NNNNN` |
| Open a ticket | `main` | `[Chore] Open ACSRCH-NNNNN` |
| Close and release | `main` | `[Chore] Close ACSRCH-NNNNN, release vX.Y.Z` (`release` skill) |
| Other upkeep | `main` | `[Chore] <subject>` |

If ticket work is about to be committed on `main`, stop and ask the user.

Before a ticket branch is ready to merge, it adds at least one line under
`## [Unreleased]` in `CHANGELOG.md` (style: `release` skill).

## Steps

1. `git status` and `git diff`. Know what is in the commit.
2. For code changes, run `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test`. If it fails, tell the user and do not
   commit unless they say to.
3. Stage named files: `git add <path> …`. Never `git add -A` or `git add .`: they stage
   stray files. Never stage `.acsrch-memory/`; never force-add it.
4. `git commit -m "<subject>"`, with a second `-m` for a body only if needed.

## Message style: smart caveman

- Subject: imperative mood, at most 72 characters, no trailing full stop.
- Say what changed. Use exact technical words.
- Body only for a *why* the diff does not show: 1–3 short lines.
- No filler, no hedging, no recap of the diff.
- Never point into `.acsrch-memory/`.

Good:

```
ACSRCH-00001 Parse statements inside using and try blocks
[Chore] Open ACSRCH-00001
```

Too long: `ACSRCH-00001 This commit updates the parser in order to basically add support for blocks`

Too short: `ACSRCH-00001 fix parser`

## Find a ticket's commits

```bash
git log --oneline --grep 'ACSRCH-00001'
git show --stat <sha>
```
