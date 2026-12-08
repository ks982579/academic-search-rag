# CLAUDE.md

Guidance for Claude Code in this repository.

Local search over the user's academic papers, for their master's thesis. Rust CLI.
Indexes each paper folder's `paper.md` (made by researchinator's `paper-convert`) into a
SurrealDB 4.x server. Embeddings from Ollama (`qwen3-embedding:8b`). Hybrid search:
vector (HNSW) + keyword (BM25), merged with `search::rrf`. Claude Code calls it, later
through a skill.

## Constraints

- **Read-only on the library.** Never write into a paper folder.
- **No hard-coded folders.** The folder and the collection name are arguments. Thesis
  papers (`~/Projects/researchinator/research/000_ver_maths_papers/`) are one collection;
  they will later move into the larger library.
- **Collections stay separate.** One SurrealDB database per collection. A search reads
  one collection only.
- **Bibliographic facts come from the folder's `*.ris`, then `*.bib`, then `paper.md`'s
  YAML front matter**, never from a model.
- **The user starts the database** (`surreal start`, own script). The tool does not
  start it. If it is not running, fail with a clear message.
- **Credentials never in git.**

## Commands

```bash
cargo build                 # build
cargo run -- <args>         # run the CLI
cargo test                  # tests
```

<!-- TODO: the index and search commands, once built. -->

## Code

Follow `docs/CODING-PRINCIPLES.md`. In priority order, code is correct, testable,
self-describing, then secure. Third-party packages enter only through a thin wrapper
(facade) the project owns. Small files; single-purpose functions.

Check command (tests and lint): `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test`. Run it before claiming anything works.

## Documents

| Document | Holds |
|---|---|
| `README.md` | What the project is and how to run it |
| `DESIGN.md` | Goals, non-goals and dated decisions |
| `docs/ARCHITECTURE.md` | Module map, data flow, third-party wrappers |
| `docs/CODING-PRINCIPLES.md` | How code is written here |
| `TICKETS.md` | The work queue |
| `CHANGELOG.md` | Released changes, one version per merged ticket |

## Tickets

The project acronym is **ACSRCH**. Tickets are `ACSRCH-NNNNN`, five digits,
in `TICKETS.md`. IDs uppercase; directories and branches lowercase (`acsrch-00001`).

| Step | Skill | Result |
|---|---|---|
| Add a ticket | `new-ticket` | User story in `TICKETS.md`, `Status: Backlog` |
| Plan it | `ticket-plan` | `plan.md` in local memory; user confirms assumptions; `Planned` |
| Build it | `ticket-implement` | Branch `acsrch-NNNNN-<description>`, tested commits, review; `In Progress` |
| Merge | user says "merge" | `git merge --no-ff` into main |
| Release | `release` | Version bump, tag, `Done` |
| Pause | `handoff` | `HANDOFF.md` in local memory |

Commits use the `commit` skill. Opening and closing tickets are `[Chore]` commits on
main. The user pushes.

Agents in `.claude/agents/`: `explorer`, `implementer`, `bug-fixer` and `reviewer`. They
register when a session starts. In a session started before they existed, spawn a
`general-purpose` agent whose prompt begins: "Act as the `<name>` agent: read
`.claude/agents/<name>.md` (ignore its frontmatter) and follow it exactly".

## Local memory

"Local memory" means `.acsrch-memory/`. It is not Claude Code's own auto-memory.

```
.acsrch-memory/
├── HANDOFF.md            # only when no ticket is active
└── acsrch-NNNNN/
    ├── plan.md           # ticket-plan writes; ticket-implement logs into it
    ├── HANDOFF.md        # handoff skill
    └── notes.md          # anything else for the ticket
```

It is private to this checkout (excluded in `.git/info/exclude`): never commit or
force-add it. Committed files must not depend on it. State what a reader needs in the
committed file itself.

## Versioning

Semantic versions `vX.Y.Z`. The version source is `Cargo.toml`. Each ticket branch
adds lines under `## [Unreleased]` in `CHANGELOG.md`. After the merge, the `release`
skill picks the bump, dates the entries, commits and tags.

- Patch: bug fix, refactor, docs. Minor: new feature or non-breaking update.
- Breaking change: minor while below 1.0.0, major from 1.0.0. Stay below 1.0.0 until
  the user says otherwise.

## Writing

Skills, agent files, plans, handoffs, commit messages and changelog lines use the
smart caveman style:

- Short sentences. One idea each. Start with the point.
- Exact technical words. Name the file, function, value or ticket.
- No filler ("basically", "in order to", "it's worth noting"). No hedging unless the
  uncertainty is real; then state it once.
- Correctness first: if the short version is wrong, write the longer correct one.
- Mark guesses as assumptions. Support claims with `path:line`, command output or a URL.

