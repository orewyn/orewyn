# 0100. The skills drift check

Status: accepted

## Context

The skills must change when the SDK, `cargo-orewyn`, the templates, the manifest, the WIT contracts or the SDK guides change. A model run is not deterministic and needs the network, so `cargo xtask check` cannot depend on one ([ADR 0014](0014-pre-commit-checks-instead-of-ci.md)).

## Decision

`cargo xtask skills` checks, with no network: the layout and links; every `orewyn::` path (compiled as `use` lines), `cargo orewyn` command and flag, event and contract ID and relative link; every `rust` block (compiled), `rust,ignore` block (quoting a file of the example, word for word) and `toml manifest` block (parsed by `orewyn-plugin`); coverage of every public SDK module, harness item, manifest key, command, template and SDK guide, with `skills/uncovered.toml` for the rest; and the fingerprints. `cargo xtask check` also builds and tests every example and installs the skills into a new crate (not in `--fast`).

A fingerprint is the stable hash ([ADR 0061](0061-the-stable-hash.md)) of each file that `sources.toml` lists. When a source changes and its hash does not, the check names the skill, the files and `cargo xtask skills --accept <name>`.

ponytail: a fingerprint proves that someone said they looked, not that the skill is right; the other checks prove the rest. Upgrade path: if fingerprints get accepted without a review, the manual skill evaluation moves to a scheduled run.

## Consequences

A change to the SDK cannot land with stale skills unnoticed. The cost is one `--accept` for each skill that a change touches, and the habit of reading the skill first.
