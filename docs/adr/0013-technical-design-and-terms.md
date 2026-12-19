# 0013. Adopt the technical design and its terms

Status: accepted

## Context

The owner shared the Loam technical design (TDD). It defines the cluster architecture, plugins, events, parity tiers and the roadmap, and a fixed set of terms.

## Decision

The TDD is the design reference. It is split into `docs/design/`, one topic per file. Its terms go into `docs/glossary.md` and are used in all documents and APIs: "cluster" and "instance", not "server". The crate and binary names from the milestone 0.0.1 layout (such as `loam-server`) keep their names, because the layout was specified and changing it needs the owner's approval.

## Consequences

New docs and public APIs use the TDD terms. Renaming `loam-server` is an open question for the owner.
