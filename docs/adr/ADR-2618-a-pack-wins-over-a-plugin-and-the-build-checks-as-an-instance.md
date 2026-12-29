# ADR-2618. A data pack wins over a plugin's entry, and the build checks as an instance does

## Context

[ADR-2615](ADR-2615-plugins-add-registry-entries-as-data.md) lets data packs and plugins add entries to the same registries. It does not say what happens when both add one ID. It also asks `cargo orewyn build` to refuse what an instance would refuse, which needs the checks and the vanilla data that the instance reads.

## Decision

- An entry of a data pack takes the place of a plugin's entry of the same ID. The admin's file wins, as it wins over vanilla's tags and recipes. The plugin still loads.
- The `cargo-orewyn` feature turns on the `instance` feature, and the build runs the instance's own checks against the vanilla data of the checkout, or of `OREWYN_DATA_DIR`. A crate without a `data` folder needs no vanilla data.
- At build time, an entry or tag may name only vanilla's entries and those of its own package.

## Consequences

- Installing `cargo-orewyn` compiles more and takes longer.
- One set of checks exists, so the build and the instance cannot disagree about one package alone.
- A package that names an entry of another plugin fails to build. That needs a way to name what it depends on.
