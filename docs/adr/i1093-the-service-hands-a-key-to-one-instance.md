# i1093. The service instance hands a key to one game instance at a time

Status: accepted

## Context

A player's data has one writer at a time, and a switch completes the save before the next instance loads it ([cluster services milestone](../milestones/cluster-services.md)). The game instance that the player leaves and the one that they join speak to the service instance over links of their own, so nothing orders the two.

## Decision

- A game instance **claims** a key (`Outbox::claim`). The service instance raises the epoch of the key, notes the holder and answers with the value. A key that another holder has is answered as held; the claimant asks again.
- After its last write the holder **releases** the key (`Outbox::release`). A release is a write of the outbox with an empty value, so it arrives after the writes before it, once, also after a restart.
- A claim is not kept: without a link it fails at once. It is sent after the writes that waited when it was asked, so an instance reads what it wrote.
- The epoch is the fence: writes and releases of an earlier holder are refused.
- A holder that is not linked keeps its keys for 25 seconds, counted from the end of its last link or the start of the service. Then another instance takes them over, so a killed instance does not lock its players out.
- One claim is on the way at once, and no write is sent meanwhile: an answer is as large as a value, and both sides could else wait to send.
- A key taken for a caller that has given up is released at once.
- `orewyn:service-storage` gains `claim` and `release` (version 0.3.0). The holders are a table of their own. The link protocol is version 9.

## Security

The [questions of security.md](../design/security.md#before-you-merge-a-change):

- Largest input: a key of a link message of 8 MiB at most, only from a game instance with a certificate of the cluster.
- Cost to a peer: one transaction for each claim. A game instance already may write any key.
- Silence: the link's handshake and idle timeouts. A claim waits 10 seconds.
- Panics: the messages are read by the decoder of the proxy's messages, with its depth limit.
- Default: nothing to configure.
- Logs: nothing new.

## Consequences

- An instance that is cut off for more than 25 seconds loses what it had not delivered for the keys that another took. Nothing is copied: its late writes are refused. Leases (failover milestone) will tell it to stop.
- A claim whose answer is lost with its link leaves the key held by the claimant. It claims again and releases, or the key stays with it until it is unlinked.
- A claim that an old, half-open link of an instance delivers after a claim on its new link raises the epoch again, and the instance's writes are refused.
- A rolled-back service instance has no holders, so releases for it are dropped.
