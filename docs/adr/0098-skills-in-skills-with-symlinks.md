# 0098. Skills in `skills/` with symlinks

Status: accepted. Amends [ADR 0010](0010-agent-setup.md).

## Context

ADR 0010 said custom skills are added only when a task repeats three times. Building a plugin repeats for every plugin author, so the agent skills milestone adds skills. The owner asked on 2026-12-21 for a top-level `skills/` folder with a symlink for each skill in `.agent/skills/` and in `.claude/skills/`.

## Decision

- Each skill is a folder `skills/orewyn-<topic>/` with `SKILL.md` (front matter `name` and `description`, then the steps), `sources.toml`, an `examples/` plugin and optional `reference/`. Names are kebab-case and start with `orewyn-`, so they do not clash with a plugin author's own skills.
- `.claude/skills/<name>` and `.agent/skills/<name>` are relative symlinks to `../../skills/<name>`, one for each skill and nothing else. Claude Code reads the first; other agents read the second. Some tools read `.agents/skills/` instead; we do not add a second folder without asking the owner.
- ponytail: Windows checkouts need `core.symlinks=true`. Upgrade path: `cargo xtask skills --materialize` copies the folders; build it when someone needs it.
- A skill is a procedure, not a copy of the docs. The design docs and SDK guides stay the source of truth.

## Consequences

Agents that work on a plugin find the same skills in every checkout. The skills are part of the review of every SDK change ([ADR 0100](0100-the-skills-drift-check.md), [ADR 0101](0101-the-skills-update-rule.md)).
