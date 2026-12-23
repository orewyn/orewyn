#!/bin/sh
# Refuses a merge that goes around `cargo xtask merge`, which is what pauses
# merges while main is failing (ADR 0360). The hook gets the tool call as JSON.
if grep -Eq 'mcp__github__merge_pull_request|gh +pr +merge|gh +api [^;&|]*pulls/[^ /]+/(merge|ccr/auto_merge)'; then
    echo "Merge with: cargo xtask merge <number>. It pauses merges while main is failing." >&2
    exit 2
fi
