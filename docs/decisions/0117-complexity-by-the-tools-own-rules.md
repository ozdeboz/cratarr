# 0117: Complexity by the tools' own rules

- Status: accepted (the owner, 2026-12-20, by question: "aligned with standard recommended best practices")
- Date: 2026-12-22
- Amends: 0114 (proof as code), in 0.19's complexity ratchet (the owner, 2026-12-06): one score and one list for all three
  codebases

## Context

0.19 scored every function's cognitive complexity on all three codebases (SonarSource's definition, limit 15): the server
by Clippy's `cognitive_complexity`, the page by eslint-plugin-sonarjs, Android by detekt's CognitiveComplexMethod. Our own
ratchet (`scripts/gate/complexity.mjs`) read their reports against one list, `complexity.txt`: a function not listed never
goes over, a listed one never scores higher, and the list only shrinks.

Each tool already has a way to hold old findings while failing new ones: Clippy's `#[expect]`, which warns once it is no
longer needed; ESLint's bulk suppressions; detekt's baseline. A list of our own does the same job with a script to keep,
and moving code needs that script's own moves (`complexity.mjs move`). And Clippy's maintainers keep `cognitive_complexity`
out of use as a measure: it sits in Clippy's restriction group (lints for a project's own choosing), not in its
complexity group.

## Decision

1. **Each codebase's complexity is its tool's own rules, at error, its old findings held by the tool's own mechanism.**
   - The server: Clippy's `complexity` group denied (its `excessive_nesting` among it), with the pedantic group's
     `too_many_lines`; `cognitive_complexity` dropped. Each function over them carries an `#[expect]`, which warns once
     the function no longer needs it. On the moved code, after B1b.
     The limits are Clippy's own (100 lines, 7 arguments) but the nesting's, which has none: its default, 0, reads nothing. It
     is 6. ESLint's `max-depth` and detekt's `NestedBlockDepth` are 4 by default, counted from the function; Clippy counts the
     `impl` and the function's own block before that, so in a method 6 is the same 4.
   - The page: eslint-plugin-sonarjs's `cognitive-complexity` at Sonar's own default (15), now at error. Its old findings
     are ESLint's bulk suppressions (`web/eslint-suppressions.json`, written once by `eslint --suppress-rule
     sonarjs/cognitive-complexity`, never by hand). ESLint fails on a finding the file does not hold, and on a
     suppression no longer used, so the file only shrinks (`eslint --prune-suppressions` shrinks it).
   - Android: detekt's `CognitiveComplexMethod` at 15, as before. Its old findings are detekt's baseline
     (`android/detekt-baseline.xml`, written by `--create-baseline` once). detekt fails on a finding the baseline does not
     hold, but not on an entry no longer found; the gate writes a fresh baseline beside it (detekt's own
     `--create-baseline`) and fails on any entry the fresh one lacks, so this file too only shrinks.
2. **Our own ratchet retires.** `complexity.txt` drops the page's and Android's lines now and `complexity.mjs` reads the
   server's report alone; both retire with the server's turn. (Done, with 0.20's clean-up: the gate reads each tool's own
   answer, `scripts/gate/held.mjs` the two the image runs.)
3. **The page's findings show before the commit.** lint-staged runs ESLint on the page's staged files in the pre-commit hook
   (the tracked hooks' `scripts/hooks/pre-commit`, after the privacy check; on once `git config core.hooksPath
   scripts/hooks` is set, never set for anyone; the owner's yes to install lint-staged). The gate still decides; the hook
   only says it sooner.

## Consequences

- A function newly over a limit fails where it is written, in the tool's own words, with the tool's own way to hold it; no
  list of ours names it.
- A move keeps the page's and Android's holdings as the tools key them (a file's path and the rule; detekt's by the
  function's signature): a moved file's suppressions follow by writing them again on the moved tree, never by hand.
