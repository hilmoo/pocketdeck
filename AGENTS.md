# Development Guidelines

This document contains critical information about working with this codebase. Follow these guidelines precisely.

## Comments

Default to no comment. A comment must earn its place. This applies to all code, queries, config and tests in every service.

### Write a comment only for

1. **Tooling or lint control**: build tags, codegen directives, linter suppressions, license headers.
   A suppression must say why it's needed; if it isn't needed, remove it.
2. **Non-obvious behavior forced by something we don't control** (a library, database, protocol,
   vendor service). Say why.
3. **A link** to an issue or RFC that explains a constraint the code can't express.
4. **A contract the signature can't state**: units, errors raised, ownership/lifetime,
   concurrency, side effects, what null/empty means.
5. **A TODO** that says in a few words what is still to be done. No issue link or author tag needed.

### Don't write

- Comments that restate the code, the name or a sibling comment.
- Comments explaining surprising behavior of our own code. Fix the code instead:
  - Hidden side effect or scope -> put it in the name (`updateStatusDroppingClaim`, `listIncludingDeleted`).
  - Sentinel values (`nil` UUID, `""`, `-1`) -> use an optional/nullable type or return a found flag.
  - Units in a comment (`// seconds`) -> use a duration type or put the unit in the name.
  - Strings mirroring an enum -> a real enum.
  - Section labels or step narration -> extract a named function or test case.
- Change history or commented-out code.
- Values that will drift (routes, header names, sizes). Reference the constant.
- Claims about other modules or services ("called by the billing service"). Enforce the invariant
  in code or a test.

### When editing

- Before adding a comment, ask whether a rename, a type or a smaller function removes the need.
- If you touch code with a comment, check it's still true. Fix or delete it.
- Don't claim a property of a whole group unless it holds for every member.

## Code Organization

Organize code by feature (package by feature / vertical slice), not by technical layer.
A feature is one capability of the product. Everything that capability needs lives together.

### Structure

- One directory per feature, containing its entry points, logic, data access, types,
  validation and tests.
- Name feature directories after what the product does, not after technical roles.
- Code used by two or more features goes in a clearly named shared location. Move code there
  only when a second feature actually needs it, not in anticipation.
- Keep infrastructure (logging, config, database connections, server setup) separate from
  feature code.

### Don't

- Create top-level directories by technical role (controllers, services, models,
  repositories) that collect code from many features.
- Create catch-all buckets (`utils`, `helpers`, `common`, `misc`). Name shared modules after
  what they do.
- Nest one feature's code inside another feature.

### Boundaries

- Each feature exposes a small public interface. Other features use only that, never its
  internal files.
- A feature doesn't access another feature's data storage directly. It goes through the
  owning feature's interface.
- No circular dependencies between features. Extract the shared part or merge the features.
- Enforce boundaries with tooling (import rules, module visibility, architecture tests) where
  available, not by convention alone.

### When editing

- Put new code in the feature it serves. If none fits, create a new feature.
- In existing layer-organized code, don't restructure as part of an unrelated change. Add new
  code in feature form and leave a TODO for the migration.
- If removing a feature means editing files outside its directory (beyond registration or
  wiring), that's a boundary leak. Fix it.