# 0010. Agent setup

Status: accepted

## Context

The repository is built for agentic development. A new agent session must find everything it needs in the repository.

## Decision

`AGENTS.md` is the single, tool-neutral source of agent instructions. `CLAUDE.md` imports it and adds Claude Code specifics only. `.claude/settings.json` enables the ponytail and caveman plugins from their official marketplaces, sets `PONYTAIL_DEFAULT_MODE=ultra` and `CAVEMAN_DEFAULT_MODE=ultra`, allows common cargo and git commands, and runs `cargo fmt` after edits. Caveman applies to chat only; code, commits and docs use normal English. Each ponytail shortcut carries a `ponytail:` comment with its upgrade path.

## Consequences

Agent rules live in one file. Custom commands or skills are added only when a task repeats three times.
