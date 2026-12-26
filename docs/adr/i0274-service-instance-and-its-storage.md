# i0274. A service instance keeps the cluster's shared data

Status: accepted. "No plugin" is superseded by [ADR i1075](i1075-cluster-providers-run-on-the-service-instance.md): a service instance will run the providers of cluster-scope contracts. The storage as an engine contract is superseded by [ADR i1175](i1175-only-generation-is-a-plugin-engine-contract.md): it stays a native trait.

## Context

Player data, chat, ops and bans must be the same on every instance of a cluster ([cluster services milestone](../milestones/cluster-services.md)). One instance has to keep them, and lose nothing when it is killed.

## Decision

- `mode = "service"` is a fourth [instance mode](i0264-instance-modes.md). It starts no world, plugin or game port, and refuses the listeners that a proxy refuses. Its certificate has the role `service` (`orewyn certs --service`).
- Game instances dial it (`cluster.service`, one name and address at most), and dial again when the link ends. A game instance starts and runs while the service is down. The service listens on `cluster.listen` and needs no list of game instances. It accepts game instances only; proxies are added when something needs it.
- The storage is the engine contract `orewyn:service-storage`: `open`, `get`, `put`, `close`, values of bytes by key. A missing key reads as empty over the contract (`None` in the native trait), so a value is never empty.
- Every `put` carries the epoch of its writer. A write with an older epoch than the stored one fails, and the same write twice has the effect of one. Failover can then add leases without a change to the storage.
- The only provider is the native `sqlite:storage`: one SQLite file (`service.path`), WAL with `synchronous=FULL`, one statement for each write. A plugin cannot provide the storage yet.
- No service has a message yet, so any message on a link ends it.

## Security

The [questions of security.md](../design/security.md#before-you-merge-a-change):

- Largest input: a link message of 8 MiB, refused by its length prefix, and only from a peer with a certificate of the cluster. The service takes none and ends the link.
- Cost to a peer: the link's limits on handshakes and open links ([ADR 0194](0194-link-framing-versions-and-backpressure.md)).
- Silence: the link's handshake and idle timeouts.
- Panics: no new reader. The link's reader has the fuzz target `link_reader`.
- Default: `mode` is `standalone` and `cluster.listen` is loopback. `service.storage` and `service.path` weaken nothing.
- Logs: instance names, and at `debug` the address of a refused link. No key or value is logged.

## Consequences

- Player data, chat and the outbox have a place to write to.
- An admin with no database server runs a cluster. The service is one instance: while it is down, nothing that needs it works, and the file is its only copy.
- SQLite needs a local disk; a network share does not keep the guarantee.
