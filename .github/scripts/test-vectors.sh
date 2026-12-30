#!/usr/bin/env bash
# The published test vectors that the tests of the login and link cryptography
# read, at pinned commits (docs/design/testing.md#published-test-vectors).
set -euo pipefail
cd "$(dirname "$0")/../.."

# Fetches the path $3 of github.com/C2SP/$1 at the commit $2 into
# data/vectors/$1, and keeps it as that commit has it.
fetch() {
  local out="data/vectors/$1"
  local git=(git --git-dir="$out/.git" --work-tree="$out")
  if [ "$("${git[@]}" rev-parse --verify --quiet HEAD 2>/dev/null || true)" != "$2" ]; then
    rm -rf "$out"
    git init --quiet "$out"
    "${git[@]}" fetch --quiet --depth 1 "https://github.com/C2SP/$1" "$2"
    "${git[@]}" sparse-checkout set --no-cone "/$3"
  fi
  "${git[@]}" -c core.autocrlf=false checkout --quiet --force "$2"
}

fetch wycheproof cb2308fa39a7451e03405ef4796d62dc9924d82d testvectors_v1/
fetch x509-limbo 2f39cd2649935536ee189d3bdac9fa3e46288543 limbo.json
