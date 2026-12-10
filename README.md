# academia_search

Local search over academic papers in markdown. Built for one researcher's thesis library,
used from the terminal and from Claude Code.

## Contents

- [About](#about)
- [Features](#features)
- [Tech stack](#tech-stack)
- [Architecture](#architecture)
- [Project structure](#project-structure)
- [Getting started](#getting-started)
- [Configuration](#configuration)
- [Security](#security)
- [Contributing](#contributing)
- [What's next](#whats-next)
- [Licence](#licence)
- [Acknowledgements](#acknowledgements)
- [Author](#author)

## About

Each paper folder holds a `paper.md` (converted from PDF by researchinator's
`paper-convert`) and usually one or more `*.ris` or `*.bib` citation files. `academia_search` splits each
`paper.md` into passages, embeds them with Ollama, and stores them in SurrealDB. A search
runs a vector search and a keyword (BM25) search and merges them with reciprocal rank
fusion. Each collection (for example the thesis papers) is its own database.

Status: `init`, `index` and `search` work; the Claude Code skill (ACSRCH-00007) is next. See [DESIGN.md](DESIGN.md) and [TICKETS.md](TICKETS.md).

## Features

<!-- TODO: the major features, one line each. -->

## Tech stack

| Technology | Layer | Purpose |
|---|---|---|
| Rust (edition 2024) | CLI | The program |
| SurrealDB 4.x server | Storage | Passages, vectors (HNSW), full-text (BM25), `search::rrf` |
| Ollama, `qwen3-embedding:8b` | Embedding | 4096-dim vectors via `/api/embed` |

## Architecture

<!-- TODO: a bird's-eye view in 3-5 lines. -->

Details: [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

## Project structure

```
<!-- TODO: top-level tree, one comment per entry -->
```

## Getting started

### Prerequisites

- Rust ≥ 1.95 (SurrealDB Rust SDK 4.x needs it; developed on 1.98.1)
- SurrealDB 4.x server, started by you with `scripts/start-db.sh`
- Ollama with `qwen3-embedding:8b` pulled

### Steps

1. Copy the credentials template and fill in a username and password:

   ```bash
   cp .env.example .env
   ```

2. Start the database in its own terminal (Ctrl+C stops it):

   ```bash
   ./scripts/start-db.sh
   ```

   The first start creates the root user from `.env`. Changing `.env` later does not
   change that user's password.

3. Create a collection's database and schema (safe to run again):

   ```bash
   cargo run -- init --collection thesis
   ```

   Collection names: a lowercase letter, then up to 63 lowercase letters, digits or `_`.

4. Index a library folder into the collection (needs Ollama running). The first run of
   the 303 thesis papers takes about 18 minutes; later runs embed only changed papers:

   ```bash
   cargo run -- index ~/Projects/researchinator/research/000_ver_maths_papers --collection thesis
   ```

   Each indexed paper prints `indexed <folder> (<n> passages)` to stderr, with its markdown
   and citation warnings. A paper that fails prints `<folder>: <reason>`; the run goes on
   and exits 1. stdout gets one summary line. A collection holds one library: indexing it
   from another path is refused.

5. Search a collection (needs SurrealDB and Ollama running):

   ```bash
   cargo run -- search "how is word error rate measured" --collection thesis
   ```

   Prints the 10 best passages, best first: title (year), first 3 authors, section,
   `<folder>/paper.md` and a 300-character preview cut at a word end. Options:
   `--limit <1-100>`; `--json` (one JSON array, preview text); `--json-full-text` (full
   passage text). JSON fields: `rank`, `score`, `title`, `authors`, `year` (or `null`),
   `section`, `folder`, `paper`, `position`, `text`. No match prints
   `No passages found in collection '<name>'.` (or `[]`).

6. Run the checks (needs `surreal` on `PATH`; the first build takes about 4 minutes):

   ```bash
   cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test
   ```

7. Optional: check citation reading and passage splitting on a real library folder. Read-only; prints counts, the folders with gaps and each markdown warning (`<folder>/paper.md:<line>: <problem>`):

   ```bash
   ACSRCH_LIBRARY=<library folder> cargo test real_library -- --ignored --nocapture
   ```

8. Optional: check embedding against the running Ollama (needs `qwen3-embedding:8b` pulled; the first call loads the model, about 10 s):

   ```bash
   cargo test real_ollama -- --ignored
   ```

9. Optional: index 3 real folders (the largest paper included) into a throwaway test
   server with the running Ollama; about 75 s:

   ```bash
   ACSRCH_LIBRARY=<library folder> cargo test real_library_index -- --ignored --nocapture
   ```

10. Optional: index 3 real folders that mention `WER` into a throwaway test server, then
    search them with the running Ollama; about 15 s:

    ```bash
    ACSRCH_LIBRARY=<library folder> cargo test real_library_search -- --ignored --nocapture
    ```

## Configuration

| Setting | Default | Purpose |
|---|---|---|
| `SURREAL_USER` (environment or `.env`) | none, required | SurrealDB root user. The environment wins over `.env` |
| `SURREAL_PASS` (environment or `.env`) | none, required | SurrealDB root password. Unquoted values must not contain characters bash would change; use single quotes |
| Server address | `127.0.0.1:8420` | Set in `scripts/start-db.sh` |
| Data folder | `~/.local/share/surrealdb/` | Set in `scripts/start-db.sh` |
| Ollama address | `http://127.0.0.1:11434` | Constant `embed::ENDPOINT`; proxy variables are ignored |

## Security

<!-- TODO: what applies: authentication, input validation, secrets handling, HTTP security headers. -->

## Contributing

- Work is tracked as tickets in [TICKETS.md](TICKETS.md).
- One branch per ticket: `acsrch-NNNNN-<short-description>`.
- Commit subjects start with the ticket ID: `ACSRCH-00001 <what changed>`.
- Code follows [docs/CODING-PRINCIPLES.md](docs/CODING-PRINCIPLES.md).
- Changes are recorded in [CHANGELOG.md](CHANGELOG.md).

## What's next

Planned work is in [TICKETS.md](TICKETS.md).

## Licence

<!-- TODO: licence name, and a link to the licence file. -->

## Acknowledgements

<!-- TODO: people, tools, libraries and resources that helped. -->

## Author

<!-- TODO -->
