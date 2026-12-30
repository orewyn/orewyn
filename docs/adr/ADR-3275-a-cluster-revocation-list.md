# ADR-3275. A revocation list takes one certificate back

## Context

[ADR-0120](ADR-0120-cluster-certificates.md) has no revocation, so a leaked key of one instance stays valid until its certificate expires, and the only remedy is a new CA. With the key of a proxy, whoever holds it signs player identities that game instances accept.

## Decision

- The list is an X.509 CRL in PEM, `crl.pem`, beside `ca.pem`, signed with the CA key. `orewyn certs <dir> --revoke <name>` adds the serial number of `<name>.pem` to it, raises its number and renames the instance's files to `<name>.revoked-<serial>.*`, so that a new certificate can be issued for the name.
- The admin copies `crl.pem` to every instance, as with certificates. Nothing sends it over the link: a peer that the list is about could hold it back.
- A list is taken only if the CA of the instance signed it and it is at most 1 MiB. A `crl.pem` that is present and fails this stops the start. No `crl.pem` means nothing is revoked.
- A running instance reads the file every 5 seconds. It only adds: a list that is gone, broken or lacks a revocation that the instance holds takes nothing back, and is logged as a warning.
- Both verifiers of a link refuse a revoked certificate, and an open link to a revoked peer ends.
- The list has no date after which it is refused. Its `nextUpdate` is the end of the CA and is not checked.

## Consequences

- An instance that never got the new list still accepts the revoked certificate, and so does one that restarts with an older list. A stale list is not detected: an expiry would stop a cluster whose admin did nothing wrong.
- An instance that loses `crl.pem` and restarts has forgotten its revocations.
- A revocation cannot be undone, except by stopping the instances and removing the list.
- Messages that an instance received before it read the list are still handled.
- Only a certificate whose `<name>.pem` is in the folder can be revoked. One that was replaced by deleting its files stays valid until it expires.
- A leaked `ca.key` still needs a new CA.
