---
name: new-ticket
description: Add a ticket (a user story) to TICKETS.md with the next ACSRCH-NNNNN ID, and record the evidence behind it. Use when the user asks to create, add, raise or backlog a ticket, story, bug or piece of work, or when a found bug or gap should be kept for later.
---

# New ticket

Tickets live in `TICKETS.md`. One ticket is one user story. Plans do not go in
`TICKETS.md`; `ticket-plan` writes them to local memory.

## Steps

1. Read `TICKETS.md`. The new ID is the highest `ACSRCH-NNNNN` plus one, five digits.
2. Pick the type, as in Jira: `Story` (new behaviour a user sees), `Task` (no new
   user-facing behaviour: docs, refactor, tooling) or `Bug` (wrong behaviour in built
   code).
3. Write the user story as one sentence:
   `As a <role>, I would like <outcome>, so <benefit>.`
   - State the outcome the user sees, not the implementation.
   - Reuse the roles already in `TICKETS.md`.
4. Write `Notes` with the evidence. Facts only:
   - What was observed, and the date (`On 2026-12-07 …`).
   - `path:line` references to the code involved.
   - A minimal reproduction and its result, if one was run.
   - "Read, not run" for anything not confirmed by running it.
   - Related tickets: `Related: ACSRCH-NNNNN`.
   - Never point into `.acsrch-memory/`. Copy what a reader needs into the note.
5. Show the draft to the user. Wait for them to confirm or correct it.
6. Append it to the end of `TICKETS.md`. Sub-bullets are indented with one tab.
   `StartDate` is the day the ticket is created.

```markdown
- [ ] ACSRCH-00012
	- Type: Bug
	- Status: Backlog
	- StartDate: <today, YYYY-MM-DD>
	- UserStory: As a …, I would like …, so ….
	- Notes: On <date> …
```

7. Commit only if the user asks: `[Chore] Backlog ACSRCH-NNNNN: <short title>`
   (`commit` skill).

## Later states

| Change | Skill |
|---|---|
| `Planning`, then `Planned` | `ticket-plan` |
| `In Progress` | `ticket-implement` |
| `[x]`, `Done`, `EndDate` | `release`, after the user merges |

A ticket branch never edits `TICKETS.md`: status lives on `main`. Ideas found during
work are listed for the user and added here after the merge.
