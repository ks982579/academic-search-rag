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
`paper-convert`) and a `citation.ris` or `citation.bib`. `academia_search` splits each
`paper.md` into passages, embeds them with Ollama, and stores them in SurrealDB. A search
runs a vector search and a keyword (BM25) search and merges them with reciprocal rank
fusion. Each collection (for example the thesis papers) is its own database.

Status: design only. See [DESIGN.md](DESIGN.md).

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
- SurrealDB 4.x server, started by you (`surreal start`)
- Ollama with `qwen3-embedding:8b` pulled

### Steps

<!-- TODO: clone, install, build, run, test. Explicit commands, in order. -->

## Configuration

| Setting | Default | Purpose |
|---|---|---|
| <!-- TODO: env var, flag or config key --> | | |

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
