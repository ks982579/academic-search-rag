# Architecture

How the pieces fit together. Read this before changing code; read
[CODING-PRINCIPLES.md](CODING-PRINCIPLES.md) before writing any.

This is a long-lived document: name code by file and symbol, never by line number.
Line numbers go stale.

## Overview

```mermaid
flowchart LR
    cli[cli.rs: parse args] --> main[main.rs]
    main --> init[init.rs: run_init]
    init --> name[collection.rs: CollectionName]
    init --> config[config: load_credentials]
    config --> envfile[env_file.rs: parse .env]
    init --> db[db: Database facade]
    init --> schema[schema.rs + schema.surql]
    schema --> db
    db --> surreal[(SurrealDB 127.0.0.1:8420)]
```

## Module map

| Path | Role |
|---|---|
| `src/main.rs` | Entry point. Runs the command; prints errors to stderr, exit 1 |
| `src/cli.rs` | Argument parsing (clap wrapper). Bad arguments exit 2 |
| `src/init.rs` | `init` command: validate name, load credentials, connect, create schema |
| `src/collection.rs` | `CollectionName`: rule `[a-z][a-z0-9_]{0,63}` |
| `src/config/mod.rs` | `load_credentials`: process env first, then the repo `.env` (`CARGO_MANIFEST_DIR`) |
| `src/config/env_file.rs` | Pure `.env` parser. Rejects any value bash `source` would read differently |
| `src/db/mod.rs` | `Database` facade over `surrealdb`: connect with timeout, sign in, run script |
| `src/db/test_server.rs` | Test only: spawns `surreal start memory` on a free port |
| `src/schema.rs`, `src/schema.surql` | Collection schema, `NAMESPACE`, `EMBEDDING_DIMENSIONS` |
| `src/error.rs` | `AppError`: one variant per failure, user-facing messages |
| `tests/cli.rs` | Runs the built binary: exit codes and stderr |

## Data flow

`init --collection <name>`:

1. `cli::parse_command` reads the arguments.
2. `init::run_init` validates the name with `CollectionName::parse`, before any I/O.
3. `config::load_credentials` reads `SURREAL_USER`/`SURREAL_PASS` from the environment, or parses the repo `.env` with `env_file::parse_env_file`.
4. `Database::connect` connects to `db::ENDPOINT`, signs in as root, within `CONNECT_TIMEOUT`.
5. `schema::ensure_collection_schema` fills `schema.surql` and runs it with `Database::run_script`. Every statement is `IF NOT EXISTS`.

## Third-party wrappers

Each third-party package is used only through its wrapper
([CODING-PRINCIPLES.md § 4](CODING-PRINCIPLES.md#4-third-party-packages-behind-a-facade)).

| Package | Wrapper | Offers |
|---|---|---|
| `surrealdb` 4.0.2 (`protocol-ws`; `kv-mem` in tests) | `src/db/mod.rs` | `Database::connect`, `run_script` |
| `clap` 4 | `src/cli.rs` | `parse_command` → `Command` |
| `thiserror` 2 | none (derive macro only, no runtime API) | `AppError` messages |
| `tokio` 1 | none (runtime, platform) | `#[tokio::main]`, `time::timeout` |

## Known limits

- `IF NOT EXISTS` keeps an old definition silently: changing a field type, the vector size or the analyzer needs an explicit migration (ACSRCH-00001 plan, Risks).
- Endpoint `ws://127.0.0.1:8420` is a constant matching `scripts/start-db.sh`.
- The `.env` path is baked in at build time; moving the repo needs a rebuild.
- `cargo test` needs `surreal` on `PATH` and a 16 MiB thread stack (`.cargo/config.toml`).
