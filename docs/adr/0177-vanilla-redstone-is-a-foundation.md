# 0177. vanilla:redstone is a foundation

Status: accepted

## Context

The plugin table lists `vanilla:redstone` as an extension example. The plugin implements the
block behaviour engine contract for its blocks, and only a foundation may do that
([ADR 0095](0095-the-plugin-kind-is-a-list.md)). A foundation alone may also be native.

## Decision

The kind of `vanilla:redstone` is `foundation`.

## Consequences

It can be native and run in all worlds by default. A native foundation updates only with a
restart.
