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
