# Changelog

All notable changes to academia_search are recorded here.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/). Versions
follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html); while the version is
below 1.0.0, breaking changes bump the minor version.

## [Unreleased]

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
