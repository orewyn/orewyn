#!/bin/sh
# Prints the name of the cache of the vanilla recordings: the version of
# Minecraft, a number and a hash of the data extraction. Nothing overwrites a
# cache, so raise the number when a change to test-data.sh or to a recorder needs
# new data for the same version. The hash changes by itself.
set -eu

version=$(sed -n 's/^name = "\(.*\)"$/\1/p' schema/java/version.toml)
# The files of SOURCES in extraction.rs, in its order, as `extract-data` hashes
# them into the stamp that the tests check.
model=crates/orewyn-model/src
sources=$(sed -n 's/^    "\(\.\..*\)",$/\1/p' "$model/extraction.rs")
extraction=$(cd "$model" && printf '%s\n' "${sources:?}" | xargs cat | sha256sum | cut -c1-16)
echo "vanilla-${version:?}-3-${extraction:?}"
