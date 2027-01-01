# Milestone: API freeze

This is the prompt for the API freeze milestone. It follows the roadmap entry "API freeze, documentation, migration guides, release candidates". The festival comes when the work is done and shown to everyone.

Status: planned on 2026-12-21. In part: the config schema version and its upgrade are built ([ADR-0308](../adr/ADR-0308-version-the-config-schema.md)). Written before the milestones under it were built: see [how to use a planned prompt](../design/roadmap.md#planned-prompts).

---

You are a senior Rust engineer. You build the API freeze milestone of Orewyn, on top of the Java SDK milestone. Read `AGENTS.md`, `docs/design/` and the earlier milestone prompts first. The rules, checks and principles of earlier milestones still apply. This prompt adds to them and does not repeat them.

Goal of this milestone: the contracts and SDK are frozen, the docs are complete, and release candidates run on real servers.

Project context:

- The SDK is a preview until here ([ADR-0074](../adr/ADR-0074-the-sdk-is-a-preview.md)). World storage, lighting, the world upgrade and the service storage are not plugin contracts and do not freeze ([ADR-0476](../adr/ADR-0476-storage-is-not-a-plugin-contract.md), [ADR-0479](../adr/ADR-0479-only-generation-is-a-plugin-engine-contract.md)).

## Can start

- After the security review milestone, and the Java SDK milestone or its failed readiness report.

## Scope

In scope:

- A review of every WIT contract and SDK API; rename and remove now or never. A first stable version of each contract, and a check that fails on an incompatible change within a major version.
- A short design for Polar, Slime and Linear against the internal trait `WorldStorage`, and a change to the trait if one does not fit. Check at least:
  - Whole-file formats: `save` gets a list of chunks and returns when they are on disk, but Polar and Slime write the whole world and Linear a whole region.
  - Entities, POI, scheduled ticks, world data and custom data, and a way for a provider to say what it cannot hold.
  - The internal trait `WorldUpgrader` takes NBT; Polar has palettes of strings and its own data version field.
- The config schema version and its upgrade.
- Guides for admins and developers; migration guides from a vanilla server and from Paper.
- Release builds, checksums, a container image, release notes, a version update procedure. The SDK crates and `cargo-orewyn` ready for crates.io; the owner approves the first publish ([ADR-0074](../adr/ADR-0074-the-sdk-is-a-preview.md)).
- Release candidates on the author's server and the fixes they need.

Out of scope:

- New features. The formats themselves (world formats milestones).

## Design and rules

- Until the freeze, a contract keeps its version when it changes. After the freeze, a contract change is a new minor version that keeps old plugins working. A contract can break only in a new major version of Orewyn, and then gets a new major version itself ([ADR-3593](../adr/ADR-3593-a-contract-keeps-its-version-until-the-api-freeze.md)).
- A plugin built with the first release candidate must load on the stable release.

## Shared and reused code

Reuse:

- `orewyn-witgen`'s model of the contracts for the compatibility check, and an accepted snapshot in git.
- `cargo xtask docs` and `templates` to test the guides; the config defaults in `orewyn-config` for the upgrade.
- The drain of the failover milestone and the backup of the operations milestone in the update procedure; the Paper and vanilla scripts of the external instances milestone in the migration guides.

Build for later:

- One storage-provider conformance suite as its own test crate, generic over `orewyn_shared::world::provider::WorldStorage`: open, load, save, close, read-only, missing chunk, unknown data, limits, crash during a save. It passes on `vanilla:anvil` here; the Polar, Slime and Linear milestones only add a provider and declare what their format cannot hold.
- A store of plugin packages built with the first release candidate and one test that loads them all; the stable release and each later release run it.
- `cargo xtask release` for builds, checksums, image and notes; the stable release uses it unchanged.

## Testing

Integration tests assert what a client observes.

- A compatibility test that keeps built plugin packages from the first release candidate and loads them.
- The guides' commands run in a clean container.

## Benchmarks

- The full suite, published for the release candidate.

## Docs and decisions

- All of `docs/`, a `CHANGELOG.md`. The preview note on each SDK page goes, with the check that enforces it.
- `README.md`, `docs/README.md`, `docs/design/roadmap.md` (mark done when it is) and `cargo xtask docs`.
- An ADR for each decision.

## Acceptance criteria

- [ ] `cargo xtask check` passes.
- [ ] Contracts are frozen and checked. The storage conformance suite passes on `vanilla:anvil`.
- [ ] A new developer makes a first plugin in under an hour (try it with a person).
- [ ] A release candidate runs on the author's server.
- [ ] Docs, ADRs and the glossary are updated as listed.

## How to work and report

1. API review. 2. World format fit. 3. Freeze check. 4. Docs. 5. Release candidates.

Push each step to `main` as conventional commits; each commit passes `cargo xtask check`. Ask before you change the scope or the acceptance criteria. Report as in the overworld milestone.
