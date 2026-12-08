---
name: ticket-plan
description: Plan a ACSRCH ticket - send explorer agents to gather evidence, check it, and write plan.md in local memory with acceptance criteria, assumptions, work packages and a test plan for the user to confirm. Use when the user asks to plan, scope, investigate or prepare a ticket ID.
---

# Plan a ticket

Argument: a ticket ID from `TICKETS.md`.

The main session plans. `explorer` agents (Sonnet) gather evidence so the main
session's context stays clear. Nobody changes code in this skill.

## Steps

1. **Read the ticket** in `TICKETS.md`. Missing: stop and say so. If
   `.acsrch-memory/<id>/plan.md` exists, read it and the ticket's `HANDOFF.md`; ask
   before replacing it.
2. **Start.** Create `.acsrch-memory/<id>/`. Set `Status: Planning` in `TICKETS.md`.
   If `Type` is missing, propose one in the assumptions.
3. **List the questions** the plan needs answered. Each is narrow and answerable from
   the code or docs: where is the code, who calls it, which tests cover it, how to
   reproduce the bug, what a library does in the version used.
4. **Explore.** Spawn up to 3 `explorer` agents in one message, one question each. Give
   each: the ticket ID, the user story quoted, its one question, and the files to start
   from. Ask the user before spawning more than 3.
5. **Check the evidence.** Explorers can be wrong in the same confident voice as when
   they are right. For every claim the plan depends on, read the cited lines or re-run
   the command yourself. A claim you did not check becomes an assumption.
6. **Reproduce** (bugs): if cheap, run a minimal reproduction yourself. Record the
   command and its output.
7. **Write `plan.md`** with the shape below.
8. **Ask.** Show the user the outcome, the acceptance criteria and the open questions,
   then the assumptions in this format:
   "Before I write this, here are my assumptions: 1. … Are these correct, or should I
   adjust anything?" Wait.
9. **Record answers** under `## Decisions`, quoting the user's words. If an answer does
   not pick an option, re-ask that one question with a concrete example of each option.
   Do not record a guessed mapping.
10. **Finish.** Set `Status: Planned` in `TICKETS.md` and in `plan.md`. Commit only if
    the user asks: `[Chore] Plan <ID>` (`commit` skill).

## Do not overstate

A claim is only as strong as its evidence. Label every claim in `## Evidence`:

| Label | Means |
|---|---|
| Observed | You ran it and saw the result (command + output). |
| Read | You read it in the code or docs (`path:line` or URL). |
| Inferred | Reasoned from other facts, not checked. It is an assumption. |

- "Always", "never", "all callers", "only" need a search that shows it: give the
  command and the count.
- Numbers come from a command, with the command.
- Say what was not checked.
- Version-specific facts (libraries, tools) name the version.

## Work packages

- Small and single-purpose: goal, files, tests first, done-when, depends-on.
- Lean by default: one package, two at most. More only for a big ticket, with the
  user's OK.
- Parallel only if packages touch disjoint files **and** neither needs the other's
  output.
- A bug ticket's first package starts with a reproduction test.

## Test plan rules

- Every acceptance criterion maps to a test that proves it.
- Tests are written first. Done-when names tests that fail before the code and pass
  after it.
- **Distinguishable values.** A test's expected value differs from what the old code
  gives and from any default. Write the old result next to the new one.
- **Per field.** When code reads a record's fields, each field is set off its default
  in some test.
- **Bad input.** Each failure case says what is rejected and what the user sees.

## Shape of plan.md

`plan.md` is a dated record, so `path:line` is allowed.

```markdown
# <ID> plan: <short title>

Status: Planning | Planned (confirmed <YYYY-MM-DD>)
Type: Story | Task | Bug

## Story
<quoted from TICKETS.md>

## Outcome
<what is true when this is done, observable by a user or a test>

## Acceptance criteria
- [ ] Given … when … then …

## Evidence
| Claim | Label | Source |
|---|---|---|

## Affected areas
<files, modules, docs; downstream effects>

## Out of scope

## Open questions
1. <concrete example; options and what each means; recommendation>

## Assumptions
1. <choice — reason>

## Decisions
- <YYYY-MM-DD> user: "<quote>"

## Work packages
### WP1 <name>
- Goal:
- Files:
- Tests first:
- Done when:
- Depends on:

## Test plan
| Criterion | Test | Old result → new result |
|---|---|---|

## Risks

## Implementation log
<!-- ticket-implement appends -->

## Review
<!-- ticket-implement appends -->
```

Leave a section out rather than writing "none".

## Agents

`explorer` is defined in `.claude/agents/explorer.md`. In a session started before that
file existed, spawn a `general-purpose` agent with `model: sonnet` whose prompt begins:
"Act as the `explorer` agent: read `.claude/agents/explorer.md` (ignore its frontmatter)
and follow it exactly".
