---
name: academia-search
description: Search the user's local academic papers (thesis library) and answer from the passages found, with citations. Use when the user asks what their papers say about a topic, asks to search or find something in their papers or thesis library, or types /academia-search.
argument-hint: [collection] [question]
allowed-tools: Bash(academia_search search *) Bash(rg *)
---

# Search the user's papers

Answer only from passages the tool returns. Cite each claim.

Input: `$ARGUMENTS`.

## Collection

- 2 or more words of input: the first word is the collection (example: `thesis`), the
  rest is the question.
- Tool says "Collection '<x>' does not exist": the first word was not a collection. Ask
  the user for the name. Do not stop.
- 1 word, no input, or you started on your own: ask once, unless a collection was
  already used this session. Reuse it.
- Never guess a name. No command lists collections.

## Search

One command per Bash call. No pipes, no `jq`, no `&&`. Single-quote the question.
A `'` inside the question becomes `'\''`.
A question that starts with `-` is read as a flag (exit 2). Put a word in front:
`'about -1 loss'`.

```
academia_search search '<question>' --collection <collection> --json
```

- Default limit is 10. Use `--limit <n>` (1 to 100) to change it.
- Run at most 3 searches per question: the user's words, then a rephrasing or exact
  terms (an acronym, a tool name). `rg` calls (see Quote) do not count.
- If `academia_search` is not found: tell the user to run `scripts/install.sh` in the
  academia_search repo. Stop.

## Output

One JSON array. Each hit has: `rank` (1 is best), `score`, `title`, `authors` (list),
`year` (number or null), `section`, `folder` (absolute path), `paper` (path of the
paper.md), `position` (0-based passage number in the paper), `text`.

- `[]` means nothing matched. Say so. Do not answer from general knowledge. If the user
  asks for it anyway, label that part "not from your papers".
- `text` is a preview. A passage over 300 characters is cut at a word end and ends in
  `...`. A shorter one comes whole. A preview is not a quote.

## Quote

Do not search again for full text. Copy a short plain phrase (about 4 to 8 words, no
math, no markup) from the hit's preview. Run one command on the hit's `paper` path:

```
rg -n -F -C 3 '<phrase>' '<paper>'
```

- Quote only lines `rg` printed.
- No match: try one other phrase. Still none: paraphrase with the citation. No quotation
  marks.
- `rg` only reads. Never write into a paper folder.

## Cite

- Inline: `(First author et al., year)`. One author: `(Author, year)`. Null year: `n.d.`.
- `authors` empty: inline `(Title, year)`. Sources line has no authors. Never fill in
  names from memory.
- End with a "Sources" list: title, authors, year, section, `paper` path.
- Take title, authors, year, section and path only from the JSON. Never from memory.
- Quote only text `rg` printed. Do not cite a paper the tool did not return.

## Errors

- Exit 1, "Question is empty" or "Question is N characters ...": your own fault. Fix the
  question once. Run it again.
- Other exit 1: show the stderr line as is. Stop. Do not run `scripts/start-db.sh`,
  `surreal`, `ollama serve` or `ollama pull`. The user starts those.
- Exit 2 (usage error): fix your own command once, then run it again.
