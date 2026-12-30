# ADR-3274. A cluster CA counts only within its dates

## Context

webpki takes a trust anchor as a name, a key and name constraints, so TLS does not check the dates of the cluster CA. With an expired `ca.pem`, a link accepted every certificate of that CA that was still in date.

## Decision

- The certificate verification of a link ([`Trust`](../../crates/orewyn-net/src/link/trust.rs)) checks the dates of this side's `ca.pem` at every handshake, and refuses the peer while the CA is expired or not yet valid. An instance that runs past the end of its CA opens no new link.
- `certs::issue` refuses a CA outside its dates, and ends a certificate no later than the CA.

## Consequences

- A cluster needs a new CA and new certificates before the old CA expires (10 years after it was made).
- A link that is open when the CA expires stays open, as with an instance certificate ([ADR-0145](ADR-0145-the-link-crate.md)).
- An instance with an expired CA still starts; the error of each link names the CA.
- `x509-parser` reads the dates.
