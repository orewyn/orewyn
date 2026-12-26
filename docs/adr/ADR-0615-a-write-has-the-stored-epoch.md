# ADR-0615. A write to the service storage has the stored epoch

## Context

The epoch of a key only grows, and it outlives the instance that raised it and the certificates of the cluster. A game instance that writes an epoch of its choosing, or claims an entry of an access list, shuts every later writer out of the key.

## Decision

- A write or release is made only with the stored epoch of its key, which is 0 for a key that was never claimed. Another epoch is refused, older or newer, so only a claim raises it.
- A key under `access/` cannot be claimed. Its entries have no holder and are written with epoch 0.

## Consequences

- A rolled-back service instance refuses what game instances write with the epochs of claims that it has forgotten, until they claim again.
- A game instance can still claim any other key that is free, and write it.
