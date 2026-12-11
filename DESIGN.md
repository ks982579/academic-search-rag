# academia_search: design

> Status: idea
>
> **Decided:** Rust CLI (§5) · SurrealDB server (§5) · Ollama `qwen3-embedding:8b` (§5) ·
> hybrid search with RRF (§5) · one database per collection (§5)
>
> Last updated: 2026-12-10

What the project is for and the decisions that shape it. How the code is built is in
[docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

## 1. Problem

The user's thesis library holds about 300 papers as markdown (`paper.md`, about 22 MB).
Finding which papers say what means opening them one by one. Claude Code cannot search
them either without reading whole files.

## 2. Goals

1. `index <folder> --collection <name>` indexes every paper folder with a `paper.md`.
2. Re-running `index` re-embeds only papers whose `paper.md` changed (SHA-256), and
   removes papers whose folder or `paper.md` is gone.
3. `search "<question>" --collection <name>` returns the best passages, each with title,
   authors, year (from `citation.ris` / `citation.bib`), section, folder and text.
4. `search --json` gives the same results for a Claude Code skill.
5. Exact terms (MathSpeak, WER, MathML) are found by keyword, not only by meaning.

## 3. Non-goals

- No answer generation. Claude answers from the returned passages.
- No PDF conversion. researchinator's `paper-convert` does that.
- No indexing of `brief.md`, `summary.md` or the user's notes. `paper.md` only.
- Does not start or manage the SurrealDB server.

## 4. Users

The user (one person), from the terminal, and Claude Code through a skill.

## 5. Decisions

| Date | Decision | Why | Ticket |
|---|---|---|---|
| 2026-12-07 | Rust, separate project from researchinator | User's choice | |
| 2026-12-07 | SurrealDB 4.x | User's go-to database. 4.x has HNSW, BM25 full-text and `search::rrf` built in (surrealdb.com/docs/surrealql/functions/database/search) | |
| 2026-12-08 | Embeddings from Ollama `/api/embed`, model `qwen3-embedding:8b` (4.7 GB, 4096 dims) | fastembed-rs runs Qwen3 on Candle; its CUDA build needs CUDA ≥ 12.8 for the RTX 5070 Ti (sm_120); installed nvcc is 12.0. Ollama ships its own CUDA runtime | |
| 2026-12-08 | Queries get Qwen's instruction prefix `Instruct: …\nQuery:`; passages get none | Model card: no instruction costs 1–5% retrieval quality (huggingface.co/Qwen/Qwen3-Embedding-8B) | |
| 2026-12-08 | SurrealDB server, not embedded. Data in `~/.local/share/surrealdb/`. User starts it | Embedded SurrealKV allows one process at a time: a search would fail during an index run | |
| 2026-12-08 | One SurrealDB database per collection | Thesis papers must not mix with the larger library | |
| 2026-12-08 | Chunks: split at headings, ~1,500 chars, one-paragraph overlap; title + section prefixed | Carried from the researchinator plan | |
| 2026-12-08 | Display formulas (`$$` blocks) never split, kept with the paragraph before. Long paragraphs split at sentence ends, never inside `$…$`. Tables split between rows, header repeated | No half formulas in a chunk. 1,866 `$$` blocks in 300 papers; 428 prose paragraphs and 298 tables over 1,500 chars | |
| 2026-12-08 | Skip the References section: from its heading to the next heading of the same or higher level. No heading: references stay indexed for now | Reference titles match queries and add noise. 289 of 300 papers have the heading. Same-level stop keeps appendices headed at the References level or higher; on 2026-12-09 it drops ~40k chars of deeper-headed appendix in 7 of 294 files, where stopping at any heading would leak ~25k chars of references in 3 (user kept same-level) | ACSRCH-00003 |
| 2026-12-08 | Server started by `scripts/start-db.sh`: `surrealkv://` storage, bound to `127.0.0.1:8420` | `rocksdb://` is deprecated in 4.0.2 (server log). Port 8000 is common; 8420 was free. Local only | |
| 2026-12-08 | Credentials in `.env` (git-ignored) at the repo root: `SURREAL_USER`, `SURREAL_PASS`. The script exports them; `surreal start` reads them itself | SurrealDB's own variable names (`surreal start --help`). Environment keeps the password out of `ps` output. `surreal` creates the root user only on first start | |
| 2026-12-08 | Bibliographic facts: any `*.ris` in the folder first, then `*.bib`, then the `paper.md` YAML front matter (`title`, `author`) | User's choice. 304 of 306 folders hold a `.ris` or `.bib`, 114 of them not named `citation.*`. All 306 `paper.md` have `title:`, 141 `author:`, none a year | |
| 2026-12-08 | CLI credentials: process env `SURREAL_USER`/`SURREAL_PASS`, else the repo `.env` found via `CARGO_MANIFEST_DIR` | The skill runs the CLI from other folders; one `.env` serves the script and the CLI | ACSRCH-00001 |
| 2026-12-08 | Own `.env` parser that rejects any value bash would read differently (unquoted specials, `~`, CRLF) | The server's root password was set from bash `source`; a mismatch would look like wrong credentials | ACSRCH-00001 |
| 2026-12-08 | Collection name `[a-z][a-z0-9_]{0,63}`, backticked in SurrealQL | It is interpolated into `DEFINE DATABASE`; backticks let keywords such as `null` work | ACSRCH-00001 |
| 2026-12-08 | Namespace `academia_search`; tables `paper`, `passage`; analyzer `blank,class,punct` + `lowercase,snowball(english)`; BM25 and HNSW (4096, COSINE) indexes | Verified on SurrealDB 4.0.2. Lowercase finds `WER` as `wer` | ACSRCH-00001 |
| 2026-12-08 | 5 s connect timeout | A listener that never answers made the SDK wait forever | ACSRCH-00001 |
| 2026-12-08 | Several `.ris` (or `.bib`) in a folder: `citation.ris` first, then the others by file name | User's choice. 43 folders hold several `.ris`, mostly the same paper from two exports; this rule picks the published year in 4 of the 5 folders whose years differ | ACSRCH-00002 |
| 2026-12-08 | Fields fall back one by one: each of title, authors, year comes from the first source that has it | User's choice. All sources in one folder describe the same paper | ACSRCH-00002 |
| 2026-12-08 | Own RIS and front matter readers; `.bib` through the `biblatex` crate | No maintained small RIS crate; `serde_yaml` is deprecated and `serde_yml` unsound (RUSTSEC-2025-0068); `biblatex` decodes LaTeX escapes and name parts | ACSRCH-00002 |
| 2026-12-08 | A bad citation file is a warning, not an error; only "no title from any source" fails | One broken export must not stop an index run. 1 real `.bib` fails to parse (`expected comma`), in a folder with a `.ris` | ACSRCH-00002 |
| 2026-12-09 | Title and section go only into the embedding input (`title\nsection\n\ntext`); stored `text` is bare | User's choice. A title in `text` would make BM25 match the title on every passage of the paper | ACSRCH-00003 |
| 2026-12-09 | Drop figure OCR text (`<!-- Start of picture text -->` … end) and image lines | User: "these are not words we want to match on". 2,154 blocks of OCR noise such as `Fear Hl<br>` | ACSRCH-00003 |
| 2026-12-09 | Remove HTML styling tags (`br sup sub mark u b i em strong span p div font scp`) and comments outside code and math, with one cleaner shared by titles and passages; keep other tag-shaped text | User's choice. `<eos>`, SSML `<prosody>` and MathML `<mi>` appear in prose as subject matter; styling tags (`<br>` 56,274, `<sup>` 18,108) do not | ACSRCH-00003 |
| 2026-12-09 | Malformed markdown (unclosed fence, `$$`, picture text, comment, front matter; stray picture end; a closed fence holding a heading line; a comment cut that removes a heading) is a warning with file line, not an error. `index` prints them (ACSRCH-00005) | User: a warning "for the user to review and potentially fix" the markdown file. Thesis library: 7 warnings in 303 files (1 real broken `<!--`; 6 bare `###` in prompt fences, kept by the user) | ACSRCH-00003 |
| 2026-12-09 | `<!-- -->` comments nest: each `<!--` pushes, each `-->` pops; the outermost pair is cut whole, across lines. An unclosed `<!--` warns and its text stays | User: "requires a nesting rule … like a stack and we pop on the next `-->`". First-match would leave the outer tail and a stray `-->` | ACSRCH-00003 |
| 2026-12-09 | Ollama requests send `truncate: false` and `num_ctx` 8,192 | User: "fail loudly and increase the context window". Ollama 0.40.16 defaults to a 4,096-token context and cuts longer input silently. Densest real 4,000-char passage costs 3,015 tokens | ACSRCH-00004 |
| 2026-12-09 | Query instruction: `Given a researcher's question about academic papers, retrieve passages that answer the question` | User's choice of the generic wording: the thesis papers will move into a larger library. Passages carry no instruction, so changing it needs no re-index | ACSRCH-00004 |
| 2026-12-09 | HTTP through `reqwest` 0.13, no default features | User's choice. Async like the rest; +19 crates, no TLS (local plain HTTP) | ACSRCH-00004 |
| 2026-12-09 | Ollama request timeout 120 s (own error), connect timeout 5 s (unreachable); proxy variables ignored | A cold model load takes ~10 s; "down" and "slow" need different fixes. A shell proxy would send local calls away | ACSRCH-00004 |
| 2026-12-09 | Hand-written line scanner and sentence splitter; no markdown or segmentation crate | pulldown-cmark 0.13.6 splits a `$$` block holding a blank line; unicode-segmentation 1.14.0 splits after `Dr. ` and knows nothing of `$…$` | ACSRCH-00003 |
| 2026-12-09 | `index` re-indexes a paper when its fingerprint changes: SHA-256 over `INDEX_FORMAT_VERSION`, model name, title, authors, year and `paper.md` bytes | User: "A hash would be the best choice. I think your formatted constant is a good idea to ensure we capture changes outside the paper.md as well." The title is in every embedding input; chunker fixes (ACSRCH-00013, ACSRCH-00014) bump the constant | ACSRCH-00005 |
| 2026-12-09 | `paper.folder` is the absolute path; a collection refuses a library path other than the one it holds | User: "I agree with absolute path and a guard." Without it, `index research/ --collection thesis` would remove 303 papers and embed 214 others | ACSRCH-00005 |
| 2026-12-09 | `index` needs `init` first; it then re-applies the `IF NOT EXISTS` schema | User: "Yes, init before index." A typo must not start a long run into a new database. Re-applying adds later definitions (`passage_paper`) to old collections | ACSRCH-00005 |
| 2026-12-09 | A paper that cannot be read or embedded is skipped and named; its old version stays; the run exits 1 at the end. Ollama or SurrealDB failures stop the run | User: "If one paper fails, we do not cancel the whole run. Do let the user know so they can hopefully address it. I suppose yes, we exit with 1 at the end" | ACSRCH-00005 |
| 2026-12-09 | One transaction per paper (delete old passages and paper, create new); conflicts retried up to 3 times | A search during `index` sees the old paper or the new one. Rollback verified on SurrealDB 4.0.2; conflicts seen on `mem://`, not `ws://`. The largest paper (1,215 passages) fits one websocket message | ACSRCH-00005 |
| 2026-12-09 | Paper folders are the library's direct children holding `paper.md`; dot folders skipped | Thesis library: 303 `paper.md`, all at depth 1; `.convert-staging` is `paper-convert`'s work folder | ACSRCH-00005 |
| 2026-12-10 | `search` keyword side uses `@1,OR@` (any word), not `@1@` (every word) | User's choice. On SurrealDB 4.0.2 `@1@` returns nothing for `what is wer` when no passage holds all three words; `@1,OR@` ranks the WER passage first | ACSRCH-00006 |
| 2026-12-10 | Each side offers 5 x limit candidates; HNSW EF = 2 x that; rrf k = 60; rrf merges without a cut, Rust sorts (score, folder, position) and cuts | rrf breaks ties at its own cut at random (30 runs: 3rd hit `a2` 14x, `b2` 16x). K and EF cannot be bound in 4.0.2, so only Rust integers enter the query text | ACSRCH-00006 |
| 2026-12-10 | Output: preview of 300 characters, whitespace collapsed, cut at a word end, then `...`, in the terminal and `--json`; `--json-full-text` gives the full text | User: "let's protect the context window first ... cut on the word and not a random character, followed by the "..."". Real passages: median 1,128 chars, 76% multi-line | ACSRCH-00006 |
| 2026-12-10 | Text the tool adds to output is ASCII (`...`, `et al.`, `n.d.`, `Section:`); paper data prints as stored | User: "please use ASCII characters in the terminal where possible and not unicode" | ACSRCH-00006 |
| 2026-12-10 | JSON fields `rank, score, title, authors (all), year (or null), section, folder, paper, position, text`, compact on one line | Contract for the ACSRCH-00007 skill. `position` lets a caller find neighbouring passages; `score` shows how close the cut was | ACSRCH-00006 |
| 2026-12-10 | `--limit` 1 to 100, default 10; checked by clap and again by `run_search` | rrf rejects 0 ("limit must be at least 1"); a second caller (the skill) must not reach the database with a bad limit | ACSRCH-00006 |
| 2026-12-10 | Skill source in the repo (`skills/academia-search/`); `scripts/install.sh` copies the release binary to `~/.local/bin` (no sudo) and links the skill into `~/.claude/skills` | User: "I think we need an installer script first ... getting the binary on the PATH so the session can access the tool through a command line easily." Personal skills load in every project; a symlink keeps one versioned copy | ACSRCH-00007 |
| 2026-12-10 | Skill quotes with `rg -n -F -C 3 '<phrase>' '<paper>'`, pre-approved as `Bash(rg *)`; no search re-run for full text | User: "calling the RAG again would give way more context than what the session needs". A re-run with a smaller `--limit` can reorder hits (candidates = 5 x limit). User accepted that `Bash(rg *)` also allows `rg --pre` | ACSRCH-00007 |
| 2026-12-10 | Skill collection: first word of its input; asks when missing or unknown; no default name | User's choice. CLAUDE.md: the collection name is an argument | ACSRCH-00007 |
| 2026-12-10 | SurrealDB still started by the user, not the binary; a systemd user service is planned (ACSRCH-00016) | User's choice over the binary starting it. Two searches at once could both try to start SurrealKV, which allows one process | ACSRCH-00007 |
| 2026-12-11 | Test ports from 20000-32767, each once per run; a test server that exits on start retries on a new port (max 3) | User: "Low range + retry". Bind-then-release reused ports (137 repeats in 2,000) and client sockets take ports from 32768-60999; both made `surreal` lose its port (about 1 run in 15). After: 0 failures in 90 runs | ACSRCH-00017 |

## 6. Open questions

1. `capability_of_llm-based_ai_to_verbalize_math-a__case_study` holds a 464-page
   proceedings volume (1.1 MB `paper.md`). Indexed as it is for now.
2. ~~43 folders hold more than one `.ris` file. Which one wins is open.~~ Decided 2026-12-08: `citation.ris` first, then by file name (§5, ACSRCH-00002).
