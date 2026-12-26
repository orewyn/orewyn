#!/bin/sh
# Makes everything the full suite reads that is not in git: Mojang's data and the
# recordings of the vanilla server. It accepts the Minecraft EULA. Needs Java 25
# (docs/guides/reference-chunks.md).
set -eu

version=$(sed -n 's/^pub const VERSION_NAME: &str = "\(.*\)";$/\1/p' crates/orewyn/src/version.rs)
cargo xtask extract-data --version "$version"
cargo xtask capture --accept-eula

chunks() { cargo xtask reference-chunks --accept-eula "$@"; }
for dimension in overworld nether end; do
    chunks --quick --dimension "$dimension"
    chunks --set structures --dimension "$dimension"
done
chunks --entities
for preset in flat flat_features large_biomes amplified single_biome_surface; do
    chunks --quick --set features --seed 12345 --preset "$preset"
done
chunks --quick --set structures --seed 12345 --preset flat

# Without --java the old servers take the oldest Java of the machine.
cargo xtask reference-upgrades --accept-eula --java "${JAVA:-java}"
cargo xtask slime-tool
