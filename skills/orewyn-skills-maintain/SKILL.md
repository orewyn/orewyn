---
name: orewyn-skills-maintain
description: Use when changing the Orewyn SDK, cargo-orewyn, the templates, the WIT contracts, the manifest or the SDK guides: which skills the change touches and how to pass cargo xtask skills.
---
Preview: this API can still change.

# Keep the skills current

The skills in `skills/` are the almanac for plugin authors. Every change to the SDK, `cargo-orewyn`, the templates, the manifest, the WIT contracts or the SDK guides updates the affected skills in the same commit. This skill is for work on Orewyn itself.

## Steps

1. Make the change.
2. Run `cargo xtask skills`. Each failure names the skill, the file and the fix.
3. For each skill named, read it against the change, correct it, and update its example if the code changed.
4. For each skill you read that needs no edit, run `cargo xtask skills --accept <name>`. It writes a note of your branch in `skills/<name>/reviews/`; commit it. The note says you read the skill, so do read it.
5. After a change to an example, run `cargo xtask skills-examples`. It builds each example and installs the skills into a new crate.

## Which skill a change touches

| Change | Skills |
|---|---|
| a manifest key | `orewyn-plugin-start`, `orewyn-provider`, the skill of the key |
| an event or a decision | `orewyn-game-logic` |
| commands, named permissions | `orewyn-commands` |
| mobs: `orewyn::mobs`, `templates/mob` | `orewyn-mob` |
| an engine contract in `wit/` | `orewyn-provider` |
| plugin contracts, `orewyn::contract!`, `provides` | `orewyn-contracts` |
| state hooks | `orewyn-reload` |
| the harness (`orewyn::test`) | `orewyn-testing` |
| `cargo orewyn` commands, templates | `orewyn-plugin-start` |
| the chunk model for plugins (`orewyn::chunks`), `orewyn:world-gen/api`, `test:flat`, `test:islands` | `orewyn-generator` |

## What the check does

Layout and symlinks, every `orewyn::` path and `cargo orewyn` flag and ID, every code block and manifest block, coverage of every SDK module, harness item, manifest key, command, template and guide, and drift: a branch that changes a source listed in a `sources.toml` changes that skill's folder too. A new item that no skill names fails until a skill covers it, or `skills/uncovered.toml` lists it with a reason. Rust blocks are `rust` (items), `rust,fn` (statements) or `rust,ignore` quoting a file of an example, which the examples check builds. Manifest blocks are `toml manifest`.

## Evaluate with agents

The check cannot tell whether a skill leads an agent to a working plugin. After a large change to a skill, repeat the evaluation: `cargo xtask skill-eval` makes each task's project and scores the result ([the skills guide](../../docs/guides/sdk/skills.md)).

## Add a skill

Make `skills/orewyn-<name>/` with `SKILL.md` (front matter, then "Preview: this API can still change." as the first line, at most 300 lines), `sources.toml` and `examples/`. Link it: `ln -s ../../skills/orewyn-<name> .claude/skills/orewyn-<name>` and the same in `.agent/skills/`. Run `cargo xtask skills --accept orewyn-<name>`.

## Does not cover

Writing plugins: the other skills. The rule is in `AGENTS.md`; the design is in [the plugin design](../../docs/design/plugins.md).
