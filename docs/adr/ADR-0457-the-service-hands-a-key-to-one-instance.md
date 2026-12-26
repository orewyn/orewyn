# ADR-0457. The service instance hands a key to one game instance at a time

## Context

A player's data has one writer at a time, and a switch completes the save before the next instance loads it. The two game instances speak to the service over their own links, so nothing else orders them.

## Decision

- A game instance claims a key (`Outbox::claim`). The service instance raises the epoch of the key, notes the holder and answers with the value. A key that another holder has is answered as held; the claimant asks again.
- After its last write the holder releases the key (`Outbox::release`). A release is a write of the outbox with an empty value, so it arrives after the writes before it, once, also after a restart.
- A claim is not kept: without a link it fails at once. It is sent after the writes that waited when it was asked, so an instance reads what it wrote.
- The epoch is the fence: writes and releases of an earlier holder are refused.
- A holder that is not linked keeps its keys for 25 seconds, from the end of its last link or the start of the service. Then another instance takes them over.
- One claim is on the way at once, and no write is sent meanwhile, so that both sides cannot wait to send. A claim waits 10 seconds.
- A key taken for a caller that has given up is released at once.
- The service storage has `claim` and `release`, with the holders in a table of their own.
- Only a game instance with a certificate of the cluster can claim; a link message is at most 8 MiB and is read with a depth limit.

## Consequences

- An instance cut off for more than 25 seconds loses what it had not delivered for keys that another took: its late writes are refused.
- A claim whose answer is lost with its link leaves the key held by the claimant until it claims again and releases, or is unlinked.
- A claim that an old, half-open link delivers after one on the new link raises the epoch again, and the instance's writes are refused.
- A rolled-back service instance has no holders, so releases for it are dropped.
