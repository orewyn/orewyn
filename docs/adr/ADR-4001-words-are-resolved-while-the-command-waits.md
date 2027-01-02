# ADR-4001. Words are resolved while the command that asked still waits

## Context

[ADR-3690](ADR-3690-plugin-lines-run-from-the-function-stack.md) puts what a plugin's command asks for inside a function on the function stack, so it runs after the command has ended. A plugin that takes `execute` resolves the words of its chain step by step, and what the last answer gives as the result was then lost.

## Decision

- Inside a function too, words are resolved at once, and `#[orewyn::resolved]` runs before the command ends. It can resolve again and set the command's result. Lines that it runs still go on the stack, and words asked for behind a line that waits there wait too.
- `execute if function` is a kind of word, `function`: the instance runs the function as the built-in condition does and answers whether it passed. A plugin does not work that out from the result of a line, where a function that returns nothing and one that returns 1 both give 1.

## Consequences

- Each step of a chain that resolves words nests one line deeper, so a command takes at most 31 such steps where none of them runs a line. A step past that gets no answer and is logged.
- A `return run` of a chain that ends in `run` still gets the value of the first line that the plugin runs.
- Outside a function, an answer over the plugin's 64 in a tick still waits, and the command's result is then 1.
