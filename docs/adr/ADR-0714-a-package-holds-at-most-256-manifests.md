# ADR-0714. A package holds at most 256 manifests in 1 MiB

## Context

A package that provides each vanilla mechanic and command as a plugin of its own needs more than the 64 manifests and 256 KiB of [ADR-0024](ADR-0024-manifest-in-a-custom-section.md), and each of its manifests repeats the permissions of the whole component.

## Decision

The host refuses a package with more than 256 manifests or an `orewyn:manifest` section over 1 MiB. The `orewyn:commands` section has the same 1 MiB limit. The rest of ADR-0024 holds.

## Consequences

Each manifest has 4 KiB on average. The pool of the host has places for each copy, so a full package reserves address space for 256 more plugins.
