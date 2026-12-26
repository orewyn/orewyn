# 0101. The skills update rule

Status: accepted

## Context

Skills that are right once and then drift teach agents APIs that do not exist.

## Decision

A change to the SDK, `cargo-orewyn`, the templates, the manifest, WIT contracts or the SDK guides updates the affected skills in the same commit; `cargo xtask skills` names them. `AGENTS.md` carries the rule and a fifth item in the definition of done. From the overworld milestone on, each milestone prompt has a "Skills" line under Docs and decisions, and each report lists the skills it changed and the fingerprints it accepted. A new kind of plugin work that no skill covers adds a skill or a section in the milestone that builds it.

## Consequences

Skill upkeep is part of every SDK milestone.
