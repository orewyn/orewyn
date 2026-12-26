# ADR-0017. Log in with the X25519 key exchange of 26.4

## Context

Java Edition 26.4 replaced the RSA login, and a vanilla 26.4 client cannot log in with the old flow.

## Decision

Implement the 26.4 flow:

- `key` (clientbound) carries a salt, the server name `server`, an X25519 public key in X.509 form and whether to authenticate. `key` (serverbound) carries the client's public key and a 32-byte HMAC-SHA256 integrity digest.
- HKDF-SHA256 over the shared secret, with the salt and a fixed vanilla salt, gives an AES-128 key per direction and two HMAC keys. The IVs come from `java.util.Random` seeded with `Arrays.hashCode` of the integrity digest.
- The `serverId` of the session check is an HMAC of both public keys, as 40 characters of base32hex.
- Encryption starts with `apply_options` and `options_applied`; compression starts with the options of `login_finished` and `login_acknowledged`.
- The session check URL is read from the discovery document (`discovery.session.endpoints.verify.uri`). The config key is `services-discovery-url`, and `session-timeout-ms` bounds each request to the services.

`orewyn::net::auth` holds both sides of the exchange, so the test client uses it too. Its results are tested against vectors from vanilla's `SessionKeyExchange`.

## Consequences

orewyn makes one key pair for each login, where vanilla reuses one for a while.
