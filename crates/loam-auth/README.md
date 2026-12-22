# loam-auth

Purpose: authenticate a Java Edition player. Holds the login key exchange of 26.4 ([ADR 0018](../../docs/adr/0018-login-key-exchange.md)) and the Mojang session check, and returns a neutral profile.

Public API:

- `exchange::KeyPair::generate()` and `agree(side, own_name, peer, common)`: the X25519 exchange. The `Session` it returns gives `integrity_digest()`, `verify_integrity()`, `server_id()` and `stream_keys(side)`.
- `session::SessionService::new(discovery_url, timeout)` and `has_joined(name, server_id)`: `Ok(Some(Profile))` for a verified player, `Ok(None)` for a refused one, `Err` when the services are down. An answer is read up to 256 KiB, and a discovery document read over `https` cannot name an `http` endpoint ([security standards](../../docs/design/security.md)).
- `offline_uuid(name)`: the UUID vanilla uses in offline mode.

Tests check the exchange against vectors from vanilla's own classes.

Must not depend on: `loam-protocol`, `loam-edge`, or any Java packet type.
