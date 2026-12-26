# ADR-0120. Cluster membership and role come from certificates

## Context

Instances must know that a peer belongs to the cluster and whether it is a proxy or a game instance; a game instance takes links from proxies only.

## Decision

- `orewyn certs <dir>` makes a CA (10 years) and one certificate for each instance (1 year by default), all Ed25519. An existing CA is reused, no file is overwritten, and private keys are readable by their owner only.
- A certificate carries one DNS name, `<instance>.<role>.orewyn`. The dialer checks the name with the normal TLS rules; the listener reads it and checks the role.
- The CA key is needed only to issue certificates.

## Consequences

- The CA alone decides who is in the cluster; there is no allow list.
- There is no revocation. A lost instance key stays valid until its certificate expires; the remedy is a new CA and new certificates for every instance.
- Rotation is a restart with new files.
- On Windows a key file takes the access list of its folder.
