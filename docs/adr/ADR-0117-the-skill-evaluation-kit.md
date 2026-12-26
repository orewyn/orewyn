# ADR-0117. `cargo xtask skill-eval` prepares and scores skill evaluations

## Context

`cargo xtask check` cannot run coding agents, and runs prepared and judged by hand differ.

## Decision

`cargo xtask skill-eval` holds the task prompts, makes the starting project of each with `cargo orewyn new`, and scores a folder afterwards: `cargo orewyn test` in every project, then criteria on the manifests and tests. The MOTD task also gets a hidden test. A task that speaks of "that plugin" starts from the `provider` template, not from the result of an earlier task. The tool starts no agent and calls no model.

## Consequences

- Apart from the hidden test, the criteria read what a solution declares, not what it does.
- Which skill loaded and which wrong names the agent used are recorded by hand.
