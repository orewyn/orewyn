# 0205. Operators, bans and the whitelist in vanilla's files

Status: accepted

## Context

Admins move an existing server over with its `ops.json`, `banned-players.json`, `banned-ips.json` and `whitelist.json`. The login check of the edge and the commands of the kernel both need them.

## Decision

- One store (`orewyn::model::access::Access`) reads the four files in vanilla's formats and writes a file at once when a command changes its list.
- The edge asks it at login; the kernel changes it.
- A replay gets a copy with no files, so it never writes.
- In offline mode the ID of an absent player is made from the name. In online mode only an online player can be named.

## Consequences

- A change by hand is read at the next start, or by `whitelist reload` for the whitelist.
- A cluster needs a shared store behind the same methods.
