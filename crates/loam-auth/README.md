# loam-auth

Purpose: check a player with the Mojang session server and return a neutral profile.

Public API:

- `SessionClient::has_joined(username, server_hash, ip)`: returns a `Profile` or an `AuthError`.
- `server_hash`: the Minecraft-style SHA-1 hex digest of server ID, shared secret and public key.
- `offline_uuid(name)`: the UUID vanilla uses in offline mode.
- `Profile` and `ProfileProperty`.

Must not depend on: `loam-protocol`, `loam-edge`, or any Java packet type.
