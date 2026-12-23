# 0166. Accepting forwarding in a standalone instance

Status: accepted

## Context

A standalone instance can sit behind a Velocity proxy. The proxy checks the players, and the instance then sees one address and an unencrypted link. The payload has no nonce or timestamp.

## Decision

- `forwarding.mode = "velocity"` turns it on. It replaces the check of the players: `online-mode` has no effect, and there is no encryption. A login without a validly signed answer is refused, with a message that does not say which check failed. The log does.
- The secret comes from `OREWYN_FORWARDING_SECRET` or else from `forwarding.secret-file`. It is not part of the config, so the config can be logged, compared and shared. An empty or missing secret stops the start.
- The forwarded address, UUID, name and properties replace what the connection showed. Plugins and `ops.json` see them.
- `max-connections-per-address` is not applied, because every player has the proxy's address. `max-connections` still is. The proxy limits addresses.

## Consequences

Admins must let only the proxy reach the port: someone who can read the link can send a captured answer again, and could open up to `max-connections` connections. Players cannot connect directly while it is on. A change needs a restart.
