---
name: academia-search
description: Search the user's local academic papers (thesis library) and answer from the passages found, with citations. Use when the user asks what their papers say about a topic, asks to search or find something in their papers or thesis library, or types /academia-search.
argument-hint: [collection] [question]
allowed-tools: Bash(academia_search search *)
---

# Search the user's papers

Answer only from passages the tool returns. Cite each claim.

Input: `$ARGUMENTS`. First word is the collection (example: `thesis`). Rest is the question.

## Collection

- User names it: use it.
- Not named: ask once. Reuse the answer for the session.
- Never guess a name. No command lists collections.

## Search

One command per Bash call. No pipes, no `jq`, no `&&`. Single-quote the question.
A `'` inside the question becomes `'\''`.

```
academia_search search '<question>' --collection <collection> --json
```

- Default limit is 10. Use `--limit <n>` (1 to 100) to change it.
- Run at most 3 searches per question: the user's words, then a rephrasing or exact
  terms (an acronym, a tool name).
- If `academia_search` is not found: tell the user to run `scripts/install.sh` in the
  academia_search repo. Stop.

## Output

One JSON array. Each hit has: `rank` (1 is best), `score`, `title`, `authors` (list),
`year` (number or null), `section`, `folder` (absolute path), `paper` (path of the
paper.md), `position` (0-based passage number in the paper), `text`.

- `[]` means nothing matched. Say so. Do not answer from general knowledge. If the user
  asks for it anyway, label that part "not from your papers".
- `text` is a preview of 300 characters ending in `...`. A preview is not a quote.

## Quote

Before quoting a passage, get its full text. Re-run the same question with the same
collection:

```
academia_search search '<question>' --collection <collection> --json-full-text --limit <n>
```

`<n>` is the lowest rank you want to quote. The order is fixed, so ranks match the first run.

For nearby context, Read or Grep the hit's `paper` path. Never write into a paper folder.

## Cite

- Inline: `(First author et al., year)`. One author: `(Author, year)`. Null year: `n.d.`.
- End with a "Sources" list: title, authors, year, section, `paper` path.
- Take title, authors, year, section and path only from the JSON. Never from memory.
- Quote only full text. Do not cite a paper the tool did not return.

## Errors

- Exit 1: show the stderr line as is. Stop. Do not run `scripts/start-db.sh`, `surreal`,
  `ollama serve` or `ollama pull`. The user starts those.
- Exit 2 (usage error): fix your own command once, then run it again.
