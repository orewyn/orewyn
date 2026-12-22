# 0162. Cluster certificates

Status: accepted

## Context

Instances must know that a peer belongs to the cluster, and whether it is a proxy or a game instance: a game instance takes links from proxies only.

## Decision

- `loam-server certs <dir>` makes a CA (10 years) and one certificate for each instance (1 year by default), all Ed25519. An existing CA is reused; no file is overwritten; private keys are created readable by their owner only.
- A certificate carries one DNS name, `<instance>.<role>.loam`. The dialer checks that name with the normal TLS rules; the listener reads it and checks the role.
- The CA key is needed only to issue certificates and need not be on any instance.

## Consequences

- No separate allow list: the CA decides who is in the cluster.
- There is no revocation. A lost instance key stays valid until its certificate expires; the remedy is a new CA and new certificates for every instance.
- Rotation is a restart with new files. Nothing warns before expiry yet.
- On Windows a key file takes the access list of its folder.
