# i0278. Writes to the service instance go through an outbox

Status: accepted

## Context

A game instance goes on while the service instance is away ([cluster services milestone](../milestones/cluster-services.md)). What it writes then must arrive later, once and in order, also when a link is cut between a write and its answer, and when the game instance restarts.

## Decision

- Every write to the service instance goes through the outbox of the game instance (`Instance::outbox`). There is one when `cluster.service` names a service.
- The outbox is a SQLite file (`cluster.outbox`), synced like the service storage. `Outbox::put` returns once the write is in it, so a write survives a restart of the game instance. Its answer, a `Delivery`, lasts only as long as the process.
- Writes have numbers that grow and are never used again. The file has a random stream name; the service knows a writer by the certificate's name and that stream. A new file therefore starts a new writer, and so does a copy of the file on another instance.
- The sender sends from the oldest waiting write, at most 64 ahead of the answers, and forgets a write when its answer arrives. A new link starts again at the oldest.
- The storage makes the write and notes the writer's number in one transaction. A number it has seen changes nothing. It keeps which numbers it refused (an older epoch) until the writer is past them, so that a repeated write gets the same answer. This changes `put` of `orewyn:service-storage` to version 0.2.0.
- A write that the storage fails on (such as a full disk) is not answered: the service ends the link, and the game instance sends it again with a growing wait. The writes behind it wait, to keep the order.
- The link protocol is version 8. Writes are not sent to an older service instance.

## Security

The [questions of security.md](../design/security.md#before-you-merge-a-change):

- Largest input: a key of 512 bytes and a value of 3 MiB from the outbox; the service reads a link message of 8 MiB at most, only from a game instance with a certificate of the cluster.
- Cost to a peer: one transaction for each message. A game instance already may write any key. The list of refused numbers is emptied as the writer goes on; a writer that never does is a member of the cluster.
- Silence: the link's handshake and idle timeouts.
- Panics: the messages are read by the decoder of the proxy's messages, with its depth limit; a message that is none ends the link.
- Default: `cluster.outbox` is `outbox.db` and weakens nothing. The queue holds at most 256 MiB of keys, values and rows; a full one refuses writes.
- Logs: instance names and errors. No key or value is logged.

## Consequences

- An outage loses no accepted write. Reads still fail while the service is away.
- A game instance holds values on disk, so `cluster.outbox` needs the same care as world files.
- Deleting the file loses the writes that wait.
- A service database that is put back from a backup accepts the writes that come after, and has lost those that were answered before.
