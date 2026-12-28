#!/bin/sh
# Refuses a merge that goes around `cargo xtask merge`, which squash
# merges and refuses an ADR number that main already uses (ADR-0197). The hook gets the tool call as JSON.
if grep -Eq 'mcp__github__merge_pull_request|gh +pr +merge|gh +api [^;&|]*pulls/[^ /]+/(merge|ccr/auto_merge)'; then
    echo "Merge with: cargo xtask merge <number>. It uses the merge queue, and turns on auto-merge while checks run." >&2
    exit 2
fi
