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
    main --> index[index: run_index]
    index --> walk[index/walk.rs]
    index --> citation[citation]
    index --> chunk[chunk]
    index --> fingerprint[fingerprint.rs]
    index --> embed[embed: Embedder]
    embed --> ollama[(Ollama 127.0.0.1:11434)]
    index --> db
    main --> search[search: run_search]
    search --> embed
    search --> db
    search --> output[search: text / json]
    skill[skills/academia-search: Claude Code] -->|academia_search search --json| cli
    skill -->|rg phrase| paper[(paper.md, read only)]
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
| `src/db/papers.rs` | `use_collection`, `collection_exists` (`INFO FOR NS`), `list_papers`, `replace_paper` (one transaction: delete old passages and paper, create both), `remove_paper`. `StoredPaper`, `PaperRecord`, `PassageRecord` are project types; `SurrealValue` rows stay private. Writes retry a transaction conflict up to `MAX_WRITE_ATTEMPTS` (3) |
| `src/db/root_cause.rs` | `pick_root_cause`: the first error that is not "not executed" or "cancelled"; used instead of the SDK's `check()`. `should_retry` |
| `src/db/test_server.rs` | Test only: spawns `surreal start memory` on a port from `test_ports::reserve_port`; ready when `/health` answers 200; restarts on a new port when `surreal` exits (`MAX_START_ATTEMPTS` 3) |
| `src/test_ports.rs` | Test only: every test port comes from 20000-32767, below the OS range for outgoing connections (32768-60999 here), walked once per run from a pid-based offset; `reserve_port` (released) and `bind_listener` (kept). No test binds port 0 |
| `src/schema.rs`, `src/schema.surql` | Collection schema, `NAMESPACE`, `EMBEDDING_DIMENSIONS` |
| `src/citation/mod.rs` | `CitationFields` per source, `SourceError`, `clean_title` (whitespace collapse over `styling_html::strip_styling_html`) |
| `src/styling_html.rs` | The one styling-HTML cleaner, used by `citation` and `chunk`. `strip_styling_html` removes `br sup sub mark u b i em strong span p div font scp` tags (tag = name then `>`, `/>` or `name=` attributes; one line) and nested `<!-- -->` comments outside inline code and math; `<br>` → space. Other tag-shaped text (`<eos>`, SSML, MathML, `a <b then`) stays |
| `src/spans.rs` | Masks for inline code and balanced `$…$` math, used by `styling_html` and `chunk::sentences` |
| `src/citation/folder.rs` | `read_citation(folder)`: lists `*.ris`, `*.bib`, `paper.md`; orders them; fills each field from the first source that has it. Returns `Citation` with warnings, or `CitationError` |
| `src/citation/ris.rs` | Pure RIS reader (hand-written). Strips a BOM, stops at `ER`, joins wrapped lines, year from PY, DA, then Y1. No tag lines is an error |
| `src/citation/bibtex.rs` | `biblatex` wrapper: first entry's title, authors (`prefix Last, Given, suffix`; `others` dropped), year. Defines `Sept`, `June`, `July` month names, which biblatex rejects |
| `src/citation/front_matter.rs` | Pure reader of `title:` and `author:` in `paper.md` YAML front matter (no YAML crate). `split_front_matter`: the one `---` fence scan, shared with `chunk`; skips a BOM |
| `src/citation/test_folder.rs` | Test only: temporary paper folder |
| `src/chunk/mod.rs` | `split_passages(markdown)` → `Chunks { passages, warnings }`; `Passage { section, text, position }`; `embedding_input(title, passage)`; `TARGET_CHARS` = 1,500; `MarkdownWarning`, `WarningKind` |
| `src/chunk/blocks.rs` | Line scanner: sections at ATX headings; blocks `Paragraph`, `Formula` (`$$` lines), `Table` (`\|` lines), `Fence` (```). Drops picture text and image lines (a caption after an image stays paragraph text). Warns on unclosed fence, formula, picture text; stray picture-text end; a closed fence holding a heading line |
| `src/chunk/comments.rs` | `remove_comments`: one stack pass over the body (``` fences and `$$` formulas skipped). Each `<!--` pushes, each `-->` pops; a pop that empties the stack cuts from the bottom `<!--` to it, across lines and headings. A `<!--` never closed warns and stays; a cut that removes a heading line warns (`CommentSpansHeading`); a `-->` with nothing open stays as text |
| `src/chunk/references.rs` | `is_references_heading` (References, Bibliography, Referências, Works Cited; numbering and `*`/`_` ignored); `drop_references` skips to the next heading of the same or higher level |
| `src/chunk/pack.rs` | `pack_section`: greedy packing to `TARGET_CHARS`; one-paragraph overlap; formulas kept with the paragraph before; long paragraphs split by sentence, tables by row (header repeated), fences by line |
| `src/chunk/sentences.rs` | `split_sentences`: `.`/`?`/`!` + space + capital, digit, `(` or `$`; not inside `$…$`, after an abbreviation, or after a list number |
| `src/embed/mod.rs` | `Embedder`: `embed_passages` (batches of `BATCH_SIZE` = 16, input order kept), `embed_query` (`Instruct: {QUERY_TASK}\nQuery:{question}`); shape check against `EMBEDDING_DIMENSIONS`; finds the too-long input by re-sending one at a time. `ENDPOINT` `http://127.0.0.1:11434`, `MODEL`, `CONTEXT_TOKENS` 8,192, `REQUEST_TIMEOUT` 120 s |
| `src/embed/ollama.rs` | `OllamaClient` facade over `reqwest`: one `/api/embed` request (`truncate: false`, `num_ctx`), no proxy, `CONNECT_TIMEOUT` 5 s. Maps refused or connect timeout → unreachable; request timeout; 404 with Ollama's `not found` JSON → model missing; 400 context overflow → `EmbedReply::InputTooLong`; other status → failed |
| `src/embed/stub_server.rs` | Test only: canned-reply HTTP server on a `test_ports::bind_listener` port; answers any request, `/health` too, with its next reply; records request bodies |
| `src/fingerprint.rs` | `sha256_hex(parts)`: each part length-prefixed, lower-case hex. The only module that imports `sha2` |
| `src/index/mod.rs` | `run_index`: the `index` command. `outcome_of` turns an `IndexReport` into the stdout summary and the exit error |
| `src/index/walk.rs` | `find_paper_folders`: direct children, no dot names, holding `paper.md`. A folder whose `paper.md` cannot be checked (not "not found") is kept, so it fails visibly instead of being removed |
| `src/index/paper.rs` | `inspect_paper` (citation, UTF-8 `paper.md`, fingerprint), `paper_fingerprint`, `build_records`, `classify_embed_error` (too-long input → that paper's passage position and section). `INDEX_FORMAT_VERSION` |
| `src/index/plan.rs` | Pure: `make_plan` (new, changed, unchanged, removed), `check_library_matches` (stored papers' parent = the library) |
| `src/index/report.rs` | Pure: summary, `indexed …`, warning and failure lines |
| `src/index/test_library.rs` | Test only: temporary library; `deny_access` for unreadable folders |
| `src/endpoints.rs` | `Endpoints { database, ollama }`: where the two services listen; built once in `main.rs` for `index` and `search` |
| `src/search/mod.rs` | `run_search`: the `search` command. `MIN_LIMIT`/`MAX_LIMIT` (1, 100; clap uses them too), `CANDIDATES_PER_HIT` (5). `OutputMode` (`Text`, `Json`, `JsonFullText`), `render` |
| `src/db/search.rs` | `hybrid_search`: one query, vector side `<\|K,EF\|>` and keyword side `@1,OR@` (any word), merged by `search::rrf` (k 60) with no cut; `sort_hits` (score, then folder, then position) and the cut to `limit` in Rust. `SearchHit` is a project type; `HitRow` stays private |
| `src/search/preview.rs` | Pure `preview`: whitespace collapsed; over `PREVIEW_CHARS` (300) cut at the last space at or before it, then `...`; a first word longer than 300 is cut at 300 |
| `src/search/text.rs` | Pure `format_text`: numbered hits, `<title> (<year or n.d.>)`, first `AUTHORS_SHOWN` (3) authors then `et al.`, `Section:` (left out when empty), `<folder>/paper.md`, preview. All added text is ASCII |
| `src/search/json.rs` | `format_json`: one compact JSON array; `text` is the preview, or the full text for `--json-full-text`. Output side of `serde_json` |
| `src/search/sample.rs`, `src/test_support.rs` | Test only: a `SearchHit` builder; `env`, `no_env_file` credentials helpers shared by `index` and `search` tests |
| `src/error.rs` | `AppError`: one variant per failure, user-facing messages |
| `tests/cli.rs` | Runs the built binary: exit codes and stderr |
| `skills/academia-search/SKILL.md` | Claude Code skill. Runs `academia_search search ... --json`, quotes lines found with `rg -n -F -C 3` in the hit's `paper`, cites from the JSON fields only. `allowed-tools: Bash(academia_search search *) Bash(rg *)` |
| `scripts/install.sh` | `cargo build --release`; `install -m 755` into `--bin-dir` (`~/.local/bin`); `ln -sfn` the skill dir into `--skills-dir` (`~/.claude/skills`). Replaces only its own or a dangling link; anything else at the skill path exits 1 |
| `tests/skill.rs` | SKILL.md frontmatter; every `academia_search search` line in its code blocks runs through the built binary with collection `Bad Name` and must pass clap (exit 1, not 2) |
| `tests/install.rs` | Installer into temp folders; release-build tests `#[ignore]`d |

## Data flow

`init --collection <name>`:

1. `cli::parse_command` reads the arguments.
2. `init::run_init` validates the name with `CollectionName::parse`, before any I/O.
3. `config::load_credentials` reads `SURREAL_USER`/`SURREAL_PASS` from the environment, or parses the repo `.env` with `env_file::parse_env_file`.
4. `Database::connect` connects to `db::ENDPOINT`, signs in as root, within `CONNECT_TIMEOUT`.
5. `schema::ensure_collection_schema` fills `schema.surql` and runs it with `Database::run_script`. Every statement is `IF NOT EXISTS`.

`index <library> --collection <name>`:

1. `CollectionName::parse`; the library path is canonicalised and must be a readable directory. Both before any connection.
2. Credentials, `Database::connect`, `collection_exists` (else "Run init … first"), `ensure_collection_schema` (adds definitions an older `init` lacked), `use_collection`.
3. `find_paper_folders` walks the library; none found is an error and nothing is removed.
4. `check_library_matches`: every stored `paper.folder` must sit directly in this library, else `LibraryMismatch` and nothing changes.
5. `inspect_paper` for every folder: citation, `paper.md` bytes, fingerprint = SHA-256 over `INDEX_FORMAT_VERSION`, `embed::MODEL`, title, authors, year, `paper.md`. A failure is a per-paper failure; the folder still counts as present.
6. `make_plan` against `list_papers`: unchanged papers are skipped; papers gone from disk are removed with `remove_paper`.
7. Each new or changed paper: `split_passages`, `embedding_input` per passage, one `embed_passages` call, then `replace_paper` in one transaction. Warnings print here. A too-long passage fails that paper only; any other Ollama or SurrealDB error stops the run, keeping papers already written.
8. `outcome_of`: summary on stdout; any failed paper → `PapersFailed`, exit 1.

`paper.folder` is the absolute canonical path of the paper folder; the record id is `type::record('paper', folder)`.

`search "<question>" --collection <name>`:

1. `CollectionName::parse`, blank question (`EmptyQuestion`), limit 1 to 100 (`InvalidLimit`; clap checks it too). All before any connection.
2. Credentials, `Database::connect`, `collection_exists` (else "Run init … first"), `use_collection`. No schema work, no writes.
3. `Embedder::embed_query` embeds the question with the instruction prefix. Too long → `QuestionTooLong { chars }`, counting the question only.
4. `Database::hybrid_search`, one SurrealQL query. Vector side: `embedding <|C,EF|> $vector`, C = 5 × limit candidates, EF = 2 × C. Keyword side: `text @1,OR@ $question ORDER BY score DESC LIMIT C`. `search::rrf([$vector_side, $keyword_side], $merge_limit, 60)` with `$merge_limit` = 2 × C, so rrf cuts nothing. C and EF are Rust integers written into the query (SurrealDB 4.0.2 cannot bind them); the question, vector and merge limit are bound.
5. `sort_hits` then `truncate(limit)` in Rust: rrf breaks ties at its own cut at random.
6. `render` prints text, `--json` or `--json-full-text` to stdout. Nothing goes to stderr on success.

Citations (`citation::folder::read_citation`, called by `index`):

1. List regular, non-dot files in the paper folder. Sources in order: `*.ris`, then `*.bib` (extension case-insensitive; stem `citation` first, then file name byte order), then `paper.md`.
2. Parse each source. A source that cannot be read or parsed becomes a `CitationWarning` naming the file; reading goes on.
3. Per field (title, authors, year), the first source with a value wins. No title anywhere is `CitationError::NoTitle`.
4. The folder is only read, never written.

Passages (`chunk::split_passages`, called by `index`):

1. `split_front_matter` cuts the YAML front matter; unclosed front matter is a warning and the whole text is body.
2. `blocks::parse_sections` scans lines: ATX headings start sections; ``` fences, `$$` formulas and `|` tables become blocks; picture text and image lines are dropped; `comments::remove_comments` cuts `<!-- -->` comments (nested); styling HTML is stripped. Each problem is a `MarkdownWarning` with its 1-based line in the file.
3. `references::drop_references` removes each References section up to the next heading of the same or higher level.
4. `pack::pack_section` packs each section's blocks into passages up to `TARGET_CHARS`, numbered by `position` across the paper. Stored `text` is bare; `embedding_input` adds title and section only for the vector.

Vectors (`embed::Embedder`; `embed_passages` called by `index`, `embed_query` by `search`):

1. `embed_passages` takes `embedding_input` strings; `embed_query` adds the instruction prefix to a question.
2. Inputs go to Ollama in batches of 16 with `truncate: false` and `num_ctx` 8,192. Ollama's own default (4,096, silent truncation) is never used.
3. A batch refused as too long is re-sent one input at a time; the first refused input becomes `EmbeddingInputTooLong { index, chars }`, `index` counted over the whole call.
4. Each reply must hold one vector per input, each `EMBEDDING_DIMENSIONS` long; otherwise `EmbeddingShape`. Vectors are used as Ollama returns them (already unit length).

Skill (`skills/academia-search/SKILL.md`, run by Claude Code in any folder):

1. Collection: first word of the input; asks when it is missing or the tool says it does not exist.
2. Up to 3 `academia_search search '<question>' --collection <name> --json` calls, one per Bash call (the `allowed-tools` prefix must match).
3. Quotes: a 4 to 8 word phrase from a preview, `rg -n -F -C 3 '<phrase>' '<paper>'`. No search re-run: `--limit` sets the candidate pool (`CANDIDATES_PER_HIT` x limit), so a re-run with another limit can reorder hits.
4. Errors: exit 1 is shown and stops (except empty or too-long question: one retry); exit 2 is fixed once.

## Third-party wrappers

Each third-party package is used only through its wrapper
([CODING-PRINCIPLES.md § 4](CODING-PRINCIPLES.md#4-third-party-packages-behind-a-facade)).

| Package | Wrapper | Offers |
|---|---|---|
| `surrealdb` 4.0.2 (`protocol-ws`; `kv-mem` in tests) | `src/db/` (`mod.rs`, `papers.rs`, `search.rs`, `root_cause.rs`) | `Database::connect`, `run_script`, `use_collection`, `collection_exists`, `list_papers`, `replace_paper`, `remove_paper`, `hybrid_search` |
| `biblatex` 0.12 | `src/citation/bibtex.rs` | `parse_bibtex` → `CitationFields` |
| `clap` 4 | `src/cli.rs` | `parse_command` → `Command` |
| `reqwest` 0.13 (no default features, `json`; plain HTTP, no TLS) | `src/embed/ollama.rs` | `OllamaClient::embed` → `EmbedReply` |
| `serde` 1 (derive), `serde_json` 1 | `src/embed/ollama.rs` (stub tests build JSON too); `src/search/json.rs` | Ollama request and reply bodies; `format_json` for `search --json` |
| `sha2` 0.10 (already built by `surrealdb`; adds no crate) | `src/fingerprint.rs` | `sha256_hex` |
| `thiserror` 2 | none (derive macro only, no runtime API) | `AppError` messages |
| `tokio` 1 | none (runtime, platform) | `#[tokio::main]`, `time::timeout` |

## Known limits

- `IF NOT EXISTS` keeps an old definition silently: changing a field type, the vector size or the analyzer needs an explicit migration (ACSRCH-00001 plan, Risks).
- Endpoint `ws://127.0.0.1:8420` is a constant matching `scripts/start-db.sh`.
- The `.env` path is baked in at build time; moving the repo needs a rebuild.
- `search` keyword side matches any word of the question and has no stopword filter: common words add many weak candidates; BM25 ranks rare words higher.
- `search` preview: a short first word followed by one long unbroken token (a formula, a URL) previews as that word only. 10 of 17,133 thesis passages over 300 characters preview under 200 (2026-12-10); `--json-full-text` shows all.
- `index` reads `paper.md` in place. `paper-convert` writes it with a plain copy, so a run during a conversion can index a half-written file; the next run sees a new fingerprint and fixes it.
- A changed chunker or embedding input must bump `index::paper::INDEX_FORMAT_VERSION`, or unchanged papers keep their old passages.
- A forced transaction conflict is not tested against the real database; the retry loop is tested with synthetic conflicts. Conflicts were seen on `mem://` only.
- A collection is tied to one library path. Moving the library means a new collection and a full re-embed (no `drop` yet: ACSRCH-00015).
- Disk: about 1.7 GB per 18,000 passages (scratch server, 2026-12-09).
- Ollama address `http://127.0.0.1:11434` is a constant (`embed::ENDPOINT`); ACSRCH-00012 makes it configurable.
- Text is not Unicode-normalised (NFC) before embedding. Ollama issue #20191 (open 2026-12-05): non-NFC accented or Indic text embeds differently from the reference tokenizer. Queries and passages go through the same path.
- The connect-timeout test fills a never-accepting listener's queue; it relies on Linux dropping SYNs when the queue is full.
- A too-long question reports `index: 0` and counts the instruction prefix in `chars`; ACSRCH-00006 words that error for search.
- `chunk` passages may exceed `TARGET_CHARS` when one unit cannot be cut: a sentence, a table row or a formula with its paragraph (57 of 18,543 on the thesis library, 2026-12-09; max 3,999 chars).
- A stray ``` followed by a real fence pair pairs wrongly and can swallow headings until the next ```. The closed fence that holds a heading line warns (`FenceSpansHeading`); a bare `###` inside a real code fence warns too (6 in `self-refine…`, user kept them).
- Inline code that breaks across a line does not protect a `<!--` inside it: a false `UnclosedComment` warning (text kept).
- Two currency `$` in one paragraph pair up as math: fewer sentence split points, and styling tags between them stay.
- Front matter authors without `;` are split on `,` and ` and `: a single `Last, First` becomes two names. No folder relies on it today (all with authors have a `.ris` or `.bib`).
- `cargo test` needs `surreal` on `PATH` and a 16 MiB thread stack (`.cargo/config.toml`).
- Test ports 20000-32767 assume the OS gives outgoing connections ports above 32767 (Linux default; the range test is Linux only). A program outside the tests that serves HTTP 200 on a chosen port in the moment before `surreal` binds it would pass the health check (ACSRCH-00017).
- The skill calls the installed binary: after a release it stays old until `scripts/install.sh` runs again. Moving the repo breaks the skill link and the baked-in `.env` path.
- `allowed-tools` pre-approves any `rg` command, `rg --pre <program>` included (user's choice, ACSRCH-00007).
- The skill's prose rules (citations, error handling) have no automatic test; `tests/skill.rs` checks only its frontmatter and command flags.
