# ADR-0538. Limit the complexity of a function

## Context

Line limits do not catch a short function with deeply nested branches. Clippy's `cognitive_complexity` and `excessive_nesting` do not measure this well.

## Decision

`cargo xtask check` measures, with `syn`, the cognitive complexity of each hand-written function, in the step "coding standards":

- One for each `if`, `else`, `match`, loop, labelled `break` or `continue`, and run of `&&` or `||`.
- One more for an `if`, `match` or loop for each branch, loop or closure around it.
- Nothing for the number of arms, `?`, `let ... else` or the inside of a macro. A function inside a function counts for itself.

The limit is 20. A function above it carries a mark on the line above it, with its score and a reason: `// complexity: 24, copies the order of Java's checks`. The check fails when the function scores higher or lower than its mark, or is within the limit, so a mark can only go down. The mark is in the code, not in a central list.
