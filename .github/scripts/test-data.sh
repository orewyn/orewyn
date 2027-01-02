#!/bin/sh
# Makes everything the full suite reads that is not in git: Mojang's data and the
# recordings of the vanilla server. It accepts the Minecraft EULA. Needs Java 25
# (docs/guides/reference-chunks.md).
set -eu

version=$(sed -n 's/^name = "\(.*\)"$/\1/p' schema/java/version.toml)
cargo xtask extract-data --version "$version"
cargo xtask capture --accept-eula

chunks() { cargo xtask reference-chunks --accept-eula "$@"; }
for dimension in overworld nether end; do
    chunks --quick --dimension "$dimension"
done
chunks --entities
cargo xtask reference-world --accept-eula
for preset in flat flat_features large_biomes amplified single_biome_surface; do
    chunks --quick --set features --seed 12345 --preset "$preset"
done

# Without --java the old servers take the oldest Java of the machine.
cargo xtask reference-upgrades --accept-eula --java "${JAVA:-java}"
