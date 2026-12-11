# Changelog

All notable changes to academia_search are recorded here.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/). Versions
follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html); while the version is
below 1.0.0, breaking changes bump the minor version.

## [Unreleased]

## [0.7.1] - 2026-12-11

### Fixed

- `cargo test` no longer fails at random with `DatabaseUnreachable`: test servers and stubs get ports 20000-32767, each port once per run, and a test server that loses its port restarts on another (ACSRCH-00017).

## [0.7.0] - 2026-12-10

### Added

- Claude Code skill `academia-search`: Claude runs `search --json` on a named collection, quotes lines found with `rg` in the paper, and cites title, authors, year, section and path (ACSRCH-00007).
- `scripts/install.sh`: builds the release binary into `~/.local/bin` and links the skill into `~/.claude/skills`; re-run after each release (ACSRCH-00007).

## [0.6.1] - 2026-12-10

### Added

- MIT licence (`LICENSE`); README names it.

## [0.6.0] - 2026-12-10

### Added

- `search "<question>" --collection <name>` returns the best passages, best first: title, year, first 3 authors, section, `<folder>/paper.md` and a one-line preview (300 characters, cut at a word end, then `...`). Merges meaning (vector) and words (keyword, any word of the question) with reciprocal rank fusion; equal scores sort by folder, then position. `--limit` 1 to 100, default 10. `--json` prints the same hits as one JSON array with the preview; `--json-full-text` with the full passage text. Read-only. Refuses a blank question or a limit outside 1 to 100 before connecting. ACSRCH-00006

### Changed

- A question too long for the embedding model names its own length, not "Input 0" plus the instruction prefix. ACSRCH-00006

## [0.5.0] - 2026-12-09

### Added

- `index <library> --collection <name>` stores every paper folder's passages with their vectors: direct child folders holding a `paper.md`; dot folders skipped; the library is only read. Later runs re-embed only papers whose `paper.md`, title, authors or year changed, and remove papers whose folder or `paper.md` is gone. Each paper is written in one transaction, so a failed write keeps its old version. A paper that cannot be read or embedded prints `<folder>: <reason>`, keeps its old version, and the run ends with exit 1; Ollama or SurrealDB down stops the run. Markdown and citation warnings print for each paper processed. Refuses an un-`init`ed collection, a library with no paper folders, and a library path other than the one the collection holds. ACSRCH-00005

### Changed

- Failed SurrealDB scripts name the real cause, not "not executed due to a failed transaction". ACSRCH-00005

## [0.4.0] - 2026-12-09

### Added

- Passages and questions turn into 4096-number vectors with local Ollama `qwen3-embedding:8b`, 16 per request, context 8,192 tokens. Questions get Qwen's search instruction; passages none. Input too long for the model fails and names the input, never cut silently. Ollama down, model not pulled, no answer in 120 s, or a wrong-shaped reply each give a clear error. Proxy settings are ignored for Ollama. Not yet used by a command. ACSRCH-00004

## [0.3.0] - 2026-12-09

### Added

- Each `paper.md` splits into passages of about 1,500 characters under its section heading. `$$` formulas and table rows are never cut; long tables repeat their header; References sections, figure OCR text, images and styling HTML (`<br>`, `<sup>`, `<mark>`…) are left out. Unclosed fences, formulas, comments and front matter, and fences or comments that swallow a heading, come back as warnings with the line number. Citation titles use the same HTML cleaner. Not yet used by a command. ACSRCH-00003

## [0.2.0] - 2026-12-08

### Added

- Each paper's title, authors and year are read from its folder: any `*.ris` (`citation.ris` first, then by file name), then any `*.bib`, then `paper.md` front matter. A field missing in one file comes from the next. Unreadable files are skipped with a warning. Not yet used by a command. ACSRCH-00002

## [0.1.0] - 2026-12-08

### Added

- `init --collection <name>` creates the collection's database, tables and search indexes in SurrealDB. Safe to run again. ACSRCH-00001
- Credentials come from `SURREAL_USER`/`SURREAL_PASS` in the environment, else the repo `.env`. ACSRCH-00001
- Clear one-line errors, exit code 1: server down or not answering within 5 s, wrong credentials, bad collection name, missing or unsafe `.env` value. The password is never printed. ACSRCH-00001
