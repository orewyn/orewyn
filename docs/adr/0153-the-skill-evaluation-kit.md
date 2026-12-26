# 0153. The skill evaluation kit

Status: accepted

## Context

The manual skill evaluation of the agent skills milestone gives six tasks to two coding agents. `cargo xtask check` cannot run agents ([ADR 0100](0100-the-skills-drift-check.md)), and a person who repeats the evaluation by hand prepares and judges each run differently.

## Decision

`cargo xtask skill-eval` holds the six task prompts, makes the starting project of each with `cargo orewyn new`, and scores a folder afterwards: `cargo orewyn test` in every project, then criteria on the manifests and tests. Task 1 also gets a hidden test that reads the MOTD with two player counts. The tool starts no agent and calls no model. Tasks 4 and 5 speak of "that plugin", so they start from the `foundation` template and not from the result of task 3.

ponytail: apart from the hidden test of task 1, the criteria read what a solution declares, not what it does. Upgrade path: a hidden test for each task whose behaviour can be observed without knowing the agent's names.

## Consequences

Runs are prepared and scored the same way every time. Whether the right skill loaded and which wrong names the agent used are still recorded by hand.
