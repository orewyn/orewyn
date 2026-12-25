# i1440. Limit the complexity of a function

Status: accepted

## Context

The owner asked on 2026-12-25 for deterministic checks that keep the code from becoming overcomplex. The limits so far count lines: 80 for a function, 250 for a file. A short function can still be hard to follow when its branches and loops are nested.

Clippy has two lints for this, and neither fits:

- `cognitive_complexity` counts the inside of macros and each arm of a `match`. `plugin/logs.rs`, one `match` of five log lines, scores 27, and the flat `match` that sends each player command to its handler scores 40. The functions that are hard to read are not at the top of its list.
- `excessive_nesting` sees the depth of one place, not the sum, and counts the module and `impl` blocks around a function.

## Decision

`cargo xtask check` measures the cognitive complexity of each hand-written function, in the step "coding standards". It parses the files with `syn`:

- One for each `if`, `else`, `match`, loop, labelled `break` or `continue`, and run of `&&` or `||`.
- One more for an `if`, a `match` or a loop for each branch, loop or closure around it.
- Nothing for the number of arms, `?`, `let ... else`, or the inside of a macro. A function inside a function counts for itself.

The limit is 20. When it was set, 81 of the functions in the repository were above it, 22 were above 25 and 178 above 15.

A function that has to be above the limit carries a mark on the line above it, with its score and a reason: `// complexity: 24, copies the order of Java's checks`. The check fails when the function scores higher or lower than its mark, so a mark can only go down, and when the function no longer needs it. The mark stands in the code and not in a central list, so threads that work at the same time do not meet in one file, and a moved function keeps it.

The 80 functions that were above the limit are marked "from before the limit". [#1446](https://github.com/orewyn/orewyn/issues/1446) splits them.

## Consequences

- A new function above 20 fails the check before the commit.
- A change to a marked function that adds a branch has to simplify it. One that removes a branch lowers the mark.
- The check takes about 3 seconds, with `syn` optimised in the development build.
