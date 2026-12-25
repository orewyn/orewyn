# i0272. The proxy forwards identity to the external instances that ask for it

Status: accepted

## Context

An external instance logged in by the proxy gives each player an offline UUID, no skin and the proxy's address ([ADR i0271](i0271-external-instances.md)). Paper can take the real ones with Velocity's modern forwarding; vanilla cannot.

## Decision

- Each table of `cluster.external` has `forwarding`, `"velocity"` or `"none"`. The default is `"none"`, so the proxy signs nothing that the admin did not ask for.
- The secret is the one of `[forwarding]`: `OREWYN_FORWARDING_SECRET`, or `forwarding.secret-file`. One proxy has one secret, as Velocity does, whether it accepts forwarding, sends it or both. It is read at start, and only if an instance needs it.
- The answer is written by the module that reads it ([ADR 0165](0165-one-module-for-velocity-modern-forwarding.md)), and only to a question on `velocity:player_info`.
- With `"velocity"`, an instance that ends the login without asking is refused: it would have given the player another identity, and their data there would be under it.

## Consequences

- Run against Paper 26.4.1 by hand: it showed the forwarded UUID and address, and refused an answer signed with another secret. The checks test against orewyn's own accepting side.
- Every instance with `"velocity"` holds the shared secret. A taken one can sign any player, an operator included, for every other receiver of that secret that it reaches: the other instances, and the proxy itself if it accepts forwarding. A secret for each instance would stop that. Add `secret-file` to the table if that is needed.
