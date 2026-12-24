# 0018. Login uses the X25519 key exchange of 26.4

Status: accepted

## Context

The milestone prompt describes the login of earlier releases: an RSA key pair made at start, an encrypted shared secret, a SHA-1 server hash, `sessionserver.mojang.com/session/minecraft/hasJoined`, and AES/CFB8 with the shared secret as key and IV.

Java Edition 26.4.1 (protocol 779) changed this. The decompiled client and server (`net.minecraft.util.crypto`, `ServerLoginPacketListenerImpl`) and authlib 13.0.85 show:

- `key` (clientbound) carries a salt, the server name `server`, an X25519 public key in X.509 form, and whether to authenticate.
- `key` (serverbound) carries the client's X25519 public key and a 32-byte HMAC-SHA256 integrity digest.
- HKDF-SHA256 over the shared secret, with the salt and a fixed vanilla salt, gives an AES-128 key per direction and two HMAC keys.
- The `serverId` of the session check is an HMAC of both public keys, as 40 characters of base32hex.
- The IVs come from `java.util.Random` seeded with `Arrays.hashCode` of the integrity digest.
- Encryption starts with the new `apply_options` and `options_applied` packets; compression starts with the options of `login_finished` and `login_acknowledged`.
- The session check URL is not fixed: authlib reads it from the discovery document at `https://discovery.minecraftservices.com/minecraft/client` (`discovery.session.endpoints.verify.uri`).

A vanilla 26.4.1 client cannot log in with the RSA flow.

## Decision

Implement the 26.4 flow, since the milestone goal is that a vanilla client of the latest release logs in. `orewyn-auth` holds the exchange (both sides, so the test client uses it too) and the session check. Tests compare the derived keys, digests, `serverId` and IVs with vectors from running vanilla's own `SessionKeyExchange` with fixed key pairs.

The config key `session-server` becomes `services-discovery-url`, and `session-timeout-ms` bounds each request to the services.

Crates: x25519-dalek, hkdf, hmac, sha2 and getrandom (RustCrypto and dalek) instead of rsa and sha1; md-5 for offline IDs; reqwest with rustls for HTTPS.

## Consequences

- The acceptance criterion "RSA key pair, AES/CFB8 with the shared secret" is met in spirit (online mode with encryption and the session check) but not in its letter. The owner is told in the report.
- The server makes one key pair per login, where vanilla reuses one for a while. This costs one X25519 key generation per login.
- Integration tests run online mode against a local stub of the discovery document and session check (`orewyn::tools::testclient::StubSessionService`).
