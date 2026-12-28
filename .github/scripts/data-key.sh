#!/bin/sh
# Prints the name of the cache of the vanilla recordings: the version of
# Minecraft and a number. Nothing overwrites a cache, so raise the number when a
# change to test-data.sh, to a recorder or to the data extraction needs new data for
# the same version.
set -eu

version=$(sed -n 's/^name = "\(.*\)"$/\1/p' schema/java/version.toml)
echo "vanilla-${version:?}-2"
