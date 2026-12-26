# ADR-0156. Operators, bans and the whitelist in vanilla's files

## Context

Admins move an existing server over with its `ops.json`, `banned-players.json`, `banned-ips.json` and `whitelist.json`. The login check and the commands both need them.

## Decision

- One store (`orewyn::model::access::Access`) reads the four files in vanilla's formats and writes a file at once when a command changes its list.
- The edge asks it at login; the kernel changes it.
- A replay gets a copy with no files, so it never writes.
- In offline mode the ID of an absent player is made from the name. In online mode an absent player is looked up ([ADR-0329](ADR-0329-offline-players-by-name.md)).

## Consequences

A change by hand is read at the next start, or by `whitelist reload` for the whitelist.
