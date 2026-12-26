# ADR-0297. The proxy forwards identity to the external instances that ask for it

## Context

Without forwarding, an external instance gives each player an offline UUID, no skin and the proxy's address. Paper can take the real ones with Velocity's modern forwarding; vanilla cannot.

## Decision

- Each table of `cluster.external` has `forwarding`, `"velocity"` or `"none"`. The default is `"none"`, so the proxy signs nothing that the admin did not ask for.
- The secret is the one of `[forwarding]`: `OREWYN_FORWARDING_SECRET`, or `forwarding.secret-file`. One proxy has one secret, whether it accepts forwarding, sends it or both. It is read at start, and only if an instance needs it.
- The answer is written by the module that reads it, and only to a question on `velocity:player_info`.
- With `"velocity"`, an instance that ends the login without asking is refused: it would have given the player another identity, and their data there would be under it.

## Consequences

Every instance with `"velocity"` holds the shared secret. A taken one can sign any player, an operator included, for every other receiver of that secret that it reaches: the other instances, and the proxy itself if it accepts forwarding.
