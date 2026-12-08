This project is called "ACSRCH" so tickets are created like "ACSRCH-00000".

A ticket is a checkbox line with the ticket ID, and sub-bullets for "Type", "Status",
"StartDate" and "UserStory" (plus "EndDate" when done, and "Notes" for evidence).

- **Type:** as in Jira, three peers. `Story`: new behaviour a user sees. `Task`: work
  with no new user-facing behaviour (docs, refactor, tooling). `Bug`: wrong behaviour in
  built code. A ticket's work packages, in its plan, play the role of Jira sub-tasks.
- **Status:** `Backlog` → `Planning` → `Planned` → `In Progress` → `Done`. `Done` means
  merged to main and released.

Work for a ticket happens on a branch named `acsrch-NNNNN-<short-description>`,
whose commits start with the ticket ID. Opening and closing tickets are `[Chore]`
commits on main.

- [x] ACSRCH-00001
	- Type: Task
	- Status: Done
	- StartDate: 2026-12-08
	- EndDate: 2026-12-08
	- UserStory: As the researcher, I would like the CLI to read `.env`, connect to the SurrealDB server and set up a collection's schema, so later commands have a working database and a clear error when the server is down.
	- Notes: On 2026-12-08 the server runs on `127.0.0.1:8420` via `scripts/start-db.sh`; a `RETURN 1;` query with the `.env` credentials (`SURREAL_USER`, `SURREAL_PASS`) returned OK. `Cargo.toml` has no dependencies; `src/main.rs` is the cargo template. Agreed: namespace `academia_search`, one database per collection, named by `--collection`. Schema needs an HNSW index (4096 dims) and a BM25 full-text index (DESIGN.md §5). Rust >= 1.95 for SurrealDB SDK 4.x (README.md). Error when server down: CLAUDE.md Constraints.

- [x] ACSRCH-00002
	- Type: Task
	- Status: Done
	- StartDate: 2026-12-08
	- EndDate: 2026-12-08
	- UserStory: As the researcher, I would like each paper's title, authors and year read from its own citation files, so search results name papers correctly without a model guessing.
	- Notes: On 2026-12-08, in `~/Projects/researchinator/research/000_ver_maths_papers/`: 306 folders hold `paper.md`; 304 hold a `.ris` or `.bib`; 114 of those are not named `citation.*` (example: `a_call_for_clarity_in_reporting_bleu_scores/mcr6arx5qr.ris`); 2 hold neither. 43 folders hold more than one `.ris` (which wins is open, DESIGN.md §6). Order: `*.ris`, then `*.bib`, then `paper.md` YAML front matter. Front matter: `title:` in all 306, `author:` in 141, year in 0. No database needed; testable on the real folder.

- [ ] ACSRCH-00003
	- Type: Task
	- Status: Backlog
	- StartDate: 2026-12-08
	- UserStory: As the researcher, I would like each `paper.md` split into passages that keep formulas and tables whole and skip the References section, so search returns readable, complete passages.
	- Notes: Rules from DESIGN.md §5 (read, not re-run on 2026-12-08): split at headings, ~1,500 chars, one-paragraph overlap, title + section prefixed; `$$` blocks never split and kept with the paragraph before; long paragraphs split at sentence ends, never inside `$…$`; tables split between rows with the header repeated; References skipped from its heading to the next heading of the same or higher level. DESIGN.md counts: 1,866 `$$` blocks, 428 prose paragraphs and 298 tables over 1,500 chars, 289 of 300 papers with a References heading. `paper.md` starts with YAML front matter (observed 2026-12-08), which must not become a passage. No database needed.

- [ ] ACSRCH-00004
	- Type: Task
	- Status: Backlog
	- StartDate: 2026-12-08
	- UserStory: As the researcher, I would like passages and questions turned into vectors by the local Ollama model, so search can match by meaning.
	- Notes: On 2026-12-08 `ollama list` shows `qwen3-embedding:8b` (4.7 GB). DESIGN.md §5: Ollama `/api/embed`, 4096 dims; queries get the prefix `Instruct: …\nQuery:`, passages get none. Default URL `http://localhost:11434` (agreed 2026-12-08). Clear error if Ollama is down or the model is missing.

- [ ] ACSRCH-00005
	- Type: Story
	- Status: Backlog
	- StartDate: 2026-12-08
	- UserStory: As the researcher, I would like `index <folder> --collection <name>` to store every paper's passages and re-embed only changed papers on later runs, so the search index stays current without redoing 300 papers.
	- Notes: DESIGN.md §2 goals 1–2: index every folder with `paper.md`; re-embed only papers whose `paper.md` SHA-256 changed; remove papers whose folder or `paper.md` is gone. Read-only on the library (CLAUDE.md). Related: ACSRCH-00001, ACSRCH-00002, ACSRCH-00003, ACSRCH-00004.

- [ ] ACSRCH-00006
	- Type: Story
	- Status: Backlog
	- StartDate: 2026-12-08
	- UserStory: As the researcher, I would like `search "<question>" --collection <name>` to return the best passages with title, authors, year, section and folder, so I can find which papers say what without opening them.
	- Notes: DESIGN.md §2 goals 3–5: vector (HNSW) + keyword (BM25) merged with `search::rrf`; `--json` gives the same results for a skill; exact terms (MathSpeak, WER, MathML) found by keyword. Reads one collection only (CLAUDE.md). Default 10 results, `--limit` to change (agreed 2026-12-08). Related: ACSRCH-00001, ACSRCH-00004, ACSRCH-00005.

- [ ] ACSRCH-00007
	- Type: Story
	- Status: Backlog
	- StartDate: 2026-12-08
	- UserStory: As the researcher, I would like a Claude Code skill that runs `search --json`, so Claude can answer questions from my papers with citations.
	- Notes: DESIGN.md §4: Claude Code uses the tool through a skill. §3: no answer generation in the tool; Claude answers from the returned passages. Related: ACSRCH-00006.
