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

- [x] ACSRCH-00003
	- Type: Task
	- Status: Done
	- StartDate: 2026-12-08
	- EndDate: 2026-12-09
	- UserStory: As the researcher, I would like each `paper.md` split into passages that keep formulas and tables whole and skip the References section, so search returns readable, complete passages.
	- Notes: Rules from DESIGN.md §5 (read, not re-run on 2026-12-08): split at headings, ~1,500 chars, one-paragraph overlap, title + section prefixed; `$$` blocks never split and kept with the paragraph before; long paragraphs split at sentence ends, never inside `$…$`; tables split between rows with the header repeated; References skipped from its heading to the next heading of the same or higher level. DESIGN.md counts: 1,866 `$$` blocks, 428 prose paragraphs and 298 tables over 1,500 chars, 289 of 300 papers with a References heading. `paper.md` starts with YAML front matter (observed 2026-12-08), which must not become a passage. No database needed.

- [x] ACSRCH-00004
	- Type: Task
	- Status: Done
	- StartDate: 2026-12-08
	- EndDate: 2026-12-09
	- UserStory: As the researcher, I would like passages and questions turned into vectors by the local Ollama model, so search can match by meaning.
	- Notes: On 2026-12-08 `ollama list` shows `qwen3-embedding:8b` (4.7 GB). DESIGN.md §5: Ollama `/api/embed`, 4096 dims; queries get the prefix `Instruct: …\nQuery:`, passages get none. Default URL `http://localhost:11434` (agreed 2026-12-08). Clear error if Ollama is down or the model is missing.

- [x] ACSRCH-00005
	- Type: Story
	- Status: Done
	- StartDate: 2026-12-08
	- EndDate: 2026-12-09
	- UserStory: As the researcher, I would like `index <folder> --collection <name>` to store every paper's passages and re-embed only changed papers on later runs, so the search index stays current without redoing 300 papers.
	- Notes: DESIGN.md §2 goals 1–2: index every folder with `paper.md`; re-embed only papers whose `paper.md` SHA-256 changed; remove papers whose folder or `paper.md` is gone. Read-only on the library (CLAUDE.md). Print each `MarkdownWarning` from `chunk::split_passages` as `<folder>/paper.md:<line>: <kind>` (ACSRCH-00003 returns them; printing deferred here). Remove `#[allow(dead_code)]` on `citation`, `chunk`, `spans` and `styling_html` in `src/main.rs` once `index` calls them. Related: ACSRCH-00001, ACSRCH-00002, ACSRCH-00003, ACSRCH-00004.

- [x] ACSRCH-00006
	- Type: Story
	- Status: Done
	- StartDate: 2026-12-08
	- EndDate: 2026-12-10
	- UserStory: As the researcher, I would like `search "<question>" --collection <name>` to return the best passages with title, authors, year, section and folder, so I can find which papers say what without opening them.
	- Notes: DESIGN.md §2 goals 3–5: vector (HNSW) + keyword (BM25) merged with `search::rrf`; `--json` gives the same results for a skill; exact terms (MathSpeak, WER, MathML) found by keyword. Reads one collection only (CLAUDE.md). Default 10 results, `--limit` to change (agreed 2026-12-08). Related: ACSRCH-00001, ACSRCH-00004, ACSRCH-00005.

- [x] ACSRCH-00007
	- Type: Story
	- Status: Done
	- StartDate: 2026-12-08
	- EndDate: 2026-12-10
	- UserStory: As the researcher, I would like a Claude Code skill that runs `search --json`, so Claude can answer questions from my papers with citations.
	- Notes: DESIGN.md §4: Claude Code uses the tool through a skill. §3: no answer generation in the tool; Claude answers from the returned passages. Related: ACSRCH-00006.

- [ ] ACSRCH-00008
	- Type: Bug
	- Status: Backlog
	- StartDate: 2026-12-09
	- UserStory: As the researcher, I would like `.bib` parse warnings to point at the right place in the file, so I can find and fix a broken export.
	- Notes: On 2026-12-08 `src/citation/bibtex.rs` prepends `@string` definitions for `Sept`, `June`, `July` (biblatex 0.12 rejects these month names) before parsing. Error spans now count those bytes: `comparison_of_complex_mathematical_notation__plagiarism_detection/4035922.bib` warns `expected comma: 437-437`; before the prefix it read `363-363` (real-library runs of `real_library`, 2026-12-08). Related: ACSRCH-00002.

- [ ] ACSRCH-00009
	- Type: Bug
	- Status: Backlog
	- StartDate: 2026-12-09
	- UserStory: As the researcher, I would like a front-matter author written `Last, First` kept as one name, so papers without citation files list their authors correctly.
	- Notes: On 2026-12-08 `split_authors` in `src/citation/front_matter.rs` splits on `,` and ` and ` when the value has no `;`. Reviewer probe: `author: "Lee, Ann and Kim, Bo"` gives 4 names. `"Smith, John"` (one author) and `"John Smith, Jane Doe"` (two) look alike, so the fix needs a rule. 0 folders affected on 2026-12-08: every folder with authors has a `.ris` or `.bib`. Related: ACSRCH-00002.

- [ ] ACSRCH-00010
	- Type: Story
	- Status: Backlog
	- StartDate: 2026-12-09
	- UserStory: As the researcher, I would like `init` to tell me when an existing collection's schema differs from the current one, so a changed field or index is not silently kept old.
	- Notes: All 18 statements in `src/schema.surql` use `IF NOT EXISTS`. Observed on SurrealDB 4.0.2 during ACSRCH-00001 (2026-12-08): re-running a `DEFINE … IF NOT EXISTS` keeps the old definition with no message. Changing the vector size, a field type or the analyzer would go unnoticed. Related: ACSRCH-00001.

- [ ] ACSRCH-00011
	- Type: Task
	- Status: Backlog
	- StartDate: 2026-12-09
	- UserStory: As the researcher, I would like aborted test runs to leave no `surreal` test servers running, so stray processes do not pile up.
	- Notes: `src/db/test_server.rs` stops its `surreal start … memory` child in `impl Drop for TestServer`. Drop does not run when the test process aborts. Observed 2026-12-08 in ACSRCH-00001: a kv-mem stack overflow crash left test servers running; they were killed by pid. Related: ACSRCH-00001.

- [ ] ACSRCH-00012
	- Type: Story
	- Status: Backlog
	- StartDate: 2026-12-09
	- UserStory: As the researcher, I would like to set the SurrealDB address in one place for both the CLI and the start script, so I can change the port without a rebuild.
	- Notes: On 2026-12-09 the address is set twice: `ENDPOINT = "ws://127.0.0.1:8420"` in `src/db/mod.rs` and `BIND_ADDRESS="127.0.0.1:8420"` in `scripts/start-db.sh`. Changing one without the other makes the CLI report the server as down. `.env` is already read by both. Include the Ollama address: since ACSRCH-00004 it is the constant `ENDPOINT = "http://127.0.0.1:11434"` in `src/embed/mod.rs` (user, 2026-12-09: "Let's make the ollama address configurable, we can wait until that 00012 ticket though"). Related: ACSRCH-00001, ACSRCH-00004.

- [ ] ACSRCH-00013
	- Type: Bug
	- Status: Backlog
	- StartDate: 2026-12-09
	- UserStory: As the researcher, I would like reference lists without a References heading left out of passages, so search does not return citation lists as matches.
	- Notes: On 2026-12-09, 9 of 303 `paper.md` files have no heading that `is_references_heading` accepts (`src/chunk/references.rs:43`; script reusing the rule): `a_comparison_of_transformer_recurrent_neural__sinhala_mt`, `attention_is_all_you_need`, `audio_rendering_of_mathematical_expressions__mathml_and_latex`, `handbook_for_spoken_mathematics`, `how_to_read_a_paper_book`, `how_to_read_mathematics_a_study_guide`, `machine_translation_of_latex_based__spoken_mathematics`, `mathtalk-the_design_of_an_interface_for__using_speech`, `the_depth-to-width_interplay_in_self-attention`. In at least 2 the list sits inside a paragraph: `attention_is_all_you_need/paper.md:375` (`**References** [1] Jimmy Lei Ba…`) and `a_comparison_of_transformer_recurrent_neural__sinhala_mt/paper.md:176` (`References References **[1] D. Bahdanau…`). The other 7 not checked; some are books and may have no list. Related: ACSRCH-00003.

- [ ] ACSRCH-00014
	- Type: Bug
	- Status: Backlog
	- StartDate: 2026-12-09
	- UserStory: As the researcher, I would like dollar amounts treated as text, not math, so long passages still split at sentence ends and styling HTML between amounts is removed.
	- Notes: `math_mask` (`src/spans.rs:9`) pairs any two `$` in a paragraph as inline math. Inside it, sentence ends are not split points and `strip_styling_html` keeps tags. Known limit in `docs/ARCHITECTURE.md`. On 2026-12-09, 17 `paper.md` files have a line with two `$<digit>` amounts; most in `chain-of-thought_prompting_elicits__language_models/paper.md` (11 lines, e.g. line 541 `125% of $40.00 … = $50.00`). Affected passage count not measured. Related: ACSRCH-00003.

- [ ] ACSRCH-00015
	- Type: Story
	- Status: Backlog
	- StartDate: 2026-12-09
	- UserStory: As the researcher, I would like `drop --collection <name>` to delete a collection after I confirm, so I can retire the thesis collection once its papers move into the main library.
	- Notes: On 2026-12-09 the CLI has only `init` (`src/cli.rs`, `Command::Init`); no command removes a collection. Today it takes `REMOVE DATABASE` by hand in `surreal sql`. One collection is one SurrealDB database in namespace `academia_search` (DESIGN.md §5), so a drop removes that database only. It must ask for confirmation (type the name, or a `--yes` flag for scripts) and fail clearly if the collection does not exist. Read-only on the library: dropping never touches paper folders. Disk: about 1.7 GB per 18,000 passages (measured 2026-12-09 on a scratch server). User plan: after the thesis, move the thesis papers into the main library's collection, which re-embeds them under their new paths, then drop `thesis`. Related: ACSRCH-00001, ACSRCH-00005.

- [ ] ACSRCH-00016
	- Type: Story
	- Status: Backlog
	- StartDate: 2026-12-10
	- UserStory: As the researcher, I would like SurrealDB to start at login as a systemd user service, so searches from Claude Code work without me starting the database first.
	- Notes: On 2026-12-10 `scripts/start-db.sh` runs `exec surreal start --bind 127.0.0.1:8420 surrealkv://~/.local/share/surrealdb` in the foreground; it stops when its terminal closes. Ollama already runs as a systemd service (`systemctl is-enabled ollama` -> enabled). The user chose a user service over the binary starting the database (2026-12-10, ACSRCH-00007 planning). The CLI keeps failing with its clear message when the server is down (the CLAUDE.md rule is unchanged). Related: ACSRCH-00001, ACSRCH-00007, ACSRCH-00012 (the unit must use the same address).

- [x] ACSRCH-00017
	- Type: Bug
	- Status: Done
	- StartDate: 2026-12-10
	- EndDate: 2026-12-11
	- UserStory: As the researcher, I would like the database tests to pass on every run, so a red `cargo test` always means a real fault.
	- Notes: On 2026-12-10 a loop of `cargo test --bin academia_search` failed 2 times in 43 runs, in a different test each time: `search::tests::empty_collection_returns_no_hits`, then `db::papers::tests::failed_replace_names_the_cause_and_keeps_the_old_paper` (panicked at `src/db/papers.rs:400`: `DatabaseUnreachable { endpoint: "ws://127.0.0.1:43875" }`). The next 3 full runs passed. No `src/` change since v0.6.1, so it predates ACSRCH-00007. Cause (observed 2026-12-11 with a logging `surreal` wrapper on PATH): `TestServer::start` (`src/db/test_server.rs:17`) takes a port from `free_port()` (`:62`), which binds port 0 and releases it, then spawns `surreal`. In that window another in-process socket took the port (failed run: port 44839 given to one `surreal` only; it exited `Address already in use (os error 98)`). `wait_until_healthy` (`:40`) still passed: `StubOllama` (`src/embed/stub_server.rs:74`) answers any request, `GET /health` included, with its next canned reply. Both `unused_endpoint()` functions use the same bind-then-release. Bind-then-release repeats ports often: 137 repeats in 2,000 calls (Python, same machine). Failure rate about 1 run in 15 (3 in 49). Related: ACSRCH-00001, ACSRCH-00011.

- [ ] ACSRCH-00018
	- Type: Story
	- Status: Backlog
	- StartDate: 2026-12-11
	- UserStory: As the researcher, I would like the help text to show how to name a collection and where to run each command, so I can use the CLI without reading the README.
	- Notes: On 2026-12-11 `academia_search -h` lists only `init`, `index`, `search`; no `--collection`, no example. `init -h`, `index -h`, `search -h` show `--collection <COLLECTION>` with no description (`src/cli.rs:78-79, 85-86, 92-93`: `#[arg(long)]`, no doc comment). Nothing says commands run from any folder; a collection is a SurrealDB database, not a folder. `academia_search --version` fails: `unexpected argument '--version' found` (`src/cli.rs:68`, no `version` in `#[command]`); a stale install cannot be spotted. Want: describe `--collection` (name rule `[a-z][a-z0-9_]{0,63}`); top-level example (`init`, `index`, `search` with `--collection thesis`); say "run from any folder"; add `--version`. Help text in smart caveman style: short lines, no filler (user, 2026-12-11). Related: ACSRCH-00006, ACSRCH-00007.
