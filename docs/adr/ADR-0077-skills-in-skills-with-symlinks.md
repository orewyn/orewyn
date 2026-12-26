# ADR-0077. Skills live in `skills/` with symlinks for agents

## Context

Every plugin author repeats the work of building a plugin, so agents need it written down as skills.

## Decision

- Each skill is a folder `skills/orewyn-<topic>/` with `SKILL.md` (front matter `name` and `description`, then the steps), `sources.toml`, an `examples/` plugin and optional `reference/`. Names are kebab-case and start with `orewyn-`, so they do not clash with a plugin author's own skills.
- `.claude/skills/<name>` and `.agent/skills/<name>` are relative symlinks to `../../skills/<name>`, one for each skill and nothing else. A further folder for agents needs the owner's approval.
- A skill is a procedure, not a copy of the docs. The design docs and SDK guides stay the source of truth.

## Consequences

A Windows checkout needs `core.symlinks=true`.
