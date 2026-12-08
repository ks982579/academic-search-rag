---
name: release
description: Close a merged ACSRCH ticket and release it - pick the semantic version bump, move CHANGELOG.md's Unreleased entries into a vX.Y.Z section, bump the version, commit and tag. Use when the user asks to close a ticket, release, cut a version, or bump the version after a ticket branch is merged to main.
---

# Release

Every ticket merged to `main` is released as a new version. The version is set at
release time, on `main`, so two branches never claim the same number.

Run this only when the user asks, or right after a merge the user asked for. Never
push: the user runs `git push --follow-tags`.

## Bump rules

| Change in `[Unreleased]` | Below 1.0.0 | 1.0.0 and above |
|---|---|---|
| Bug fix, refactor, docs, internal clean-up | patch: `0.1.0 → 0.1.1` | patch |
| New feature, or non-breaking update | minor: `0.1.0 → 0.2.0` | minor |
| Breaking change (CLI, API, output format, file format) | minor: `0.1.0 → 0.2.0` | major: `1.2.0 → 2.0.0` |

- The largest bump in the release wins. A minor bump resets patch to 0; a major bump
  resets minor and patch to 0.
- Never go to 1.0.0 unless the user explicitly says to.
- First release (no `v*` tag yet): release `v0.1.0` without a bump.

## Version source: `Cargo.toml`

| File | Set the version | Lock file to stage |
|---|---|---|
| `Cargo.toml` | `version = "X.Y.Z"` under `[package]` | `Cargo.lock` (the check command updates it) |
| `pyproject.toml` | `version = "X.Y.Z"` under `[project]` | `uv.lock`, if present (`uv lock`) |
| `package.json` | `"version": "X.Y.Z"` | `package-lock.json`, if present (`npm install --package-lock-only`) |
| `none` | nothing: the tag and `CHANGELOG.md` hold the version | none |

## Steps

1. Check the state: on `main`, working tree clean, the ticket branch merged
   (`git branch --merged main`). If not, stop and tell the user.
2. Read `CHANGELOG.md`. If `## [Unreleased]` is empty, stop: the ticket needs an entry.
3. Read the current version. Pick the bump with the table above. Tell the user the
   current version, the new version and the reason in one line. Wait for them to
   confirm.
4. Edit `CHANGELOG.md`:
   - Insert `## [X.Y.Z] - <today, YYYY-MM-DD>` directly below `## [Unreleased]`, so the
     entries sit under the new version and `[Unreleased]` is empty.
   - Link references at the bottom: set `[unreleased]` to compare `vX.Y.Z...HEAD`, and
     add `[X.Y.Z]` comparing `v<previous>...vX.Y.Z` (first release:
     `releases/tag/vX.Y.Z`). If there are no links yet and the remote is on GitHub,
     add them.
5. Set the version (table above). Run `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test`. If it fails, stop and tell
   the user.
6. Close the ticket in `TICKETS.md`: `[x]`, `Status: Done`, add `EndDate: <today>`.
7. Commit and tag, staging named files only:

```bash
git add CHANGELOG.md TICKETS.md <version file> <lock file>
git commit -m "[Chore] Close ACSRCH-NNNNN, release vX.Y.Z"
git tag -a vX.Y.Z -m "vX.Y.Z"
```

8. Report the new version and tag. Remind the user: `git push --follow-tags`.

## Changelog entries (written on the ticket branch)

Ticket work adds lines under `## [Unreleased]`, grouped under `Added`, `Changed`,
`Deprecated`, `Removed`, `Fixed` or `Security`
([Keep a Changelog 1.1.0](https://keepachangelog.com/en/1.1.0/)).

- One line per change, for a person who uses the project, ending with the ticket ID.
- Smart caveman: short, exact, no filler. Say what changed for the user, not which
  function was edited.
- Start a breaking change with `**Breaking:**` and say what the user must change.

```markdown
## [Unreleased]

### Fixed

- Analyse statements inside `using` and `try` blocks (ACSRCH-00001).

### Changed

- **Breaking:** `--file` limits the entry method search to that file (ACSRCH-00009).
```
