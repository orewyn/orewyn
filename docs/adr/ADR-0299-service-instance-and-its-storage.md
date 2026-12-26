# ADR-0299. A service instance keeps the cluster's shared data

## Context

Player data, chat, ops and bans must be the same on every instance of a cluster, and nothing may be lost when the instance that keeps them is killed.

## Decision

- `mode = "service"` is an instance mode. It starts no world or game port, and refuses the listeners that a proxy refuses. Its certificate has the role `service` (`orewyn certs --service`).
- Game instances dial it (`cluster.service`, one name and address at most), and dial again when the link ends. A game instance starts and runs while the service is down. The service listens on `cluster.listen` and needs no list of game instances. It accepts game instances only.
- The storage is the native trait `ServiceStorage`, values of bytes by key. A value is never empty.
- Every `put` carries the epoch of its writer. A write with an older epoch than the stored one fails, and the same write twice has the effect of one.
- The only provider is the built-in `sqlite:storage`: one SQLite file (`service.path`), WAL with `synchronous=FULL`, one statement for each write. `service.storage` names it.
- A link message is at most 8 MiB, refused by its length prefix, and only a peer with a certificate of the cluster sends one. `cluster.listen` is loopback by default. No key or value is logged.

## Consequences

- An admin with no database server runs a cluster. The service is one instance: while it is down, nothing that needs it works, and the file is its only copy.
- SQLite needs a local disk; a network share does not keep the guarantee.
