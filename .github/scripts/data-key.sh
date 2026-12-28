#!/bin/sh
# Prints the name of the cache of the vanilla recordings: the version of
# Minecraft and a number. Nothing overwrites a cache, so raise the number when a
# change to test-data.sh, to a recorder or to the data extraction needs new data for
# the same version.
set -eu

version=$(sed -n 's/^pub const VERSION_NAME: &str = "\(.*\)";$/\1/p' crates/orewyn-model/src/version.rs)
echo "vanilla-${version:?}-3"
