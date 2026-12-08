# Coding principles

How code is written, in any language or project. This file is portable: it is copied
unchanged into each project. Project-specific rules (language, folders, tools) belong
in the project's `CLAUDE.md`.

## 1. Priorities, in order

1. **Correct.** It does what the ticket's acceptance criteria say, including edge cases
   and bad input.
2. **Testable.** Each behaviour can be proven by an automated test.
3. **Self-describing.** Names say what things are and do. A reader needs no comment to
   know *what* the code does.
4. **Secure.** Untrusted input is validated, secrets stay out of code and logs, and
   nothing runs with more access than it needs.

When two of these conflict, the higher one wins. Say so in the plan.

## 2. Testable by design

- **Separate decisions from effects.** Pure functions decide: given inputs, they return
  a result and touch nothing else. Thin outer code acts on the result (reads input,
  writes files, calls the network). Most tests target the pure half.
- **New behaviour comes with a test that fails without it.** A test that still passes
  with the change reverted proves nothing.
- **Hand in what a unit needs.** Pass collaborators in (constructor or parameters)
  instead of creating them inside, so a test can pass a fake.

## 3. Small and single-purpose

- **Functions and methods do one thing.** If the name needs "and", it does two things.
  A public method that reads as a list of steps, each a well-named private helper, is
  the target shape.
- **One reason to change per unit.** A class that parses *and* reads files *and* caches
  has three reasons. Split them, then compose them.
- **Compose behaviour; don't bake it in.** An object holds its collaborators rather
  than containing their logic.
- **Depend on small interfaces you own**, not on another module's details.
- **Small files.** Keep files short by keeping each one about one idea. Don't split one
  cohesive idea across files to make them shorter.

## 4. Third-party packages behind a facade

Code reaches a third-party package only through one thin wrapper that the project
owns. Only the wrapper imports the package. If the package changes its API, or is
swapped for another, only the wrapper changes.

- **Speak the project's language.** The wrapper offers the few operations the project
  uses, named for what the project does (`save_report(path)`), not a mirror of the
  package's whole API.
- **Don't leak the package's types.** Parameters and return values are the project's
  own types or the language's built-in ones. A caller cannot tell which package is
  underneath.
- **Thin means no decisions.** The wrapper translates calls. Business logic stays
  outside it, where it is tested without the package.
- **Test the wrapper against the real package.** Those tests fail first on an upgrade
  and show exactly what broke.
- **List every wrapper** in `docs/ARCHITECTURE.md § Third-party wrappers`.

Not wrapped:

- **The platform itself**: the language's standard library, and the framework or engine
  the project is built on. Wrapping all of it costs more than a swap would. Exception:
  one platform call with a known quirk that many call sites would repeat gets one
  small adapter.
- **Test-only tools** (test frameworks, linters). They never ship.

## 5. Self-describing code

- **Names say what a thing is or does.** `benefit_exceeds_cap()` beats `check()` plus a
  comment. No abbreviations a newcomer would have to guess.
- **Explicit types** wherever the language allows them: variables, parameters, return
  values.
- **Named constants, not magic numbers.** A number that means something gets a name
  that says what.

## 6. Comments: why, not what

The code already says what it does. A comment says *why*, and only when the reason is
not obvious:

- a value or boundary that differs from what a reader would expect;
- a workaround for an external constraint, bug or quirk;
- an order of operations that matters for a non-obvious reason.

Inline comments are one line, two at most. Doc comments on a file, class or function
state its purpose and contract and may be longer. Never restate the code:

```
# Bad: says what the code does
# Loop through users starting at index 1

# Good: says why index 1
# Skip index 0: it is the system admin account, not a real user
```

## 7. Secure by default

- **Validate at the boundary.** Input from users, files, the network or the
  environment is checked once, where it enters, and turned into the project's own
  types.
- **No secrets in code, tests or logs.** Read them from the environment or a secret
  store.
- **Least privilege.** Files, processes and tokens get only the access they need.
- **Fail closed.** On an unexpected error, refuse the action rather than allow it.
