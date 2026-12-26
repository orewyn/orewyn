# ADR-0254. The Query listener is off by default and tells little

## Context

Monitoring tools read an instance with the vanilla Query protocol over UDP. Source addresses can be forged, anyone who reaches the port can ask, and the protocol has no authentication.

## Decision

- `query.enabled` is `false`, `query.bind` is `127.0.0.1` and `query.port` is 0, which means the game port.
- `plugins` is empty, as vanilla sends it: a list of plugins tells an attacker what to look for.
- `map` is the ID of the default world, `hostname` is the `motd` and `maxplayers` is `max-players`. Query does not ask the plugins, so a request costs no tick.
- `hostport` is the port that the game listens on and `hostip` its `bind` address.
- A challenge token is not stored. It is HMAC-SHA256, with a random key for each run, of the address, the port and a 5 second step of time, cut to vanilla's range of 0 to 16777215. It is accepted for 6 steps, 25 to 30 seconds. A second handshake does not end the first token.
- One address (an IPv6 `/64`) is read 20 times a second. The counters are a fixed table of 4096, so two addresses can share a budget.
- A datagram that is not a whole request gets no answer.
- The session ID goes back byte for byte.
- The full stat is made at most every 5 seconds. Names that do not fit in one datagram are left out.
- The codec and the tokens are `orewyn::net::query`; the socket is in the binary, beside RCON. The answers are compared byte for byte with vanilla's.

## Consequences

A forged source gets at most the handshake answer, under 20 bytes; a stat goes only to who can read the answers to its address. A flood from many forged addresses can use up the budgets of honest ones while it lasts, and costs no memory. A tool sees no plugin list and only one world.
