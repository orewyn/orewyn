# 0700. The Query listener

Status: accepted

## Context

Server lists and monitoring tools read an instance with the vanilla [Query protocol](https://minecraft.wiki/w/Query), over UDP. UDP source addresses can be forged, anyone who reaches the port can ask, and vanilla answers from the state of one server that has one world.

## Decision

- `query.enabled` is `false`, `query.bind` is `127.0.0.1` and `query.port` is 0, which means the game port. Vanilla binds it with the game; orewyn follows the rule that later listeners bind to loopback.
- `plugins` is empty, as vanilla sends it. A list of plugins tells an attacker what to look for, and the protocol has no authentication.
- `map` is the ID of the default world, the one that players join, such as `orewyn:world`.
- `hostname` is the `motd` of the config and `maxplayers` is `max-players`. Plugins decide the server list entry at a tick; Query does not ask them, so that a request costs no tick.
- `hostport` is the port that the game listens on and `hostip` its `bind` address, so an instance that listens everywhere says `0.0.0.0` and names no address of the host.
- A challenge token is not stored. It is a keyed hash (HMAC-SHA256, a random key for each run) of the address, the port and a 5 second step of time, cut to vanilla's range of 0 to 16777215. It is accepted for 6 steps, so it is good for 25 to 30 seconds. Vanilla keeps a map that forged requests grow. Unlike vanilla, a second handshake does not end the first token.
- One address (an IPv6 `/64`) is read 20 times a second. The counters are a fixed table of 4096, so two addresses can share a budget.
- A datagram that is not a whole request gets no answer. Vanilla answers some short handshakes with bytes of an earlier datagram.
- The session ID goes back byte for byte. Vanilla reads it as text in a handshake and so changes bytes that are not UTF-8.
- The full stat is made at most every 5 seconds, as in vanilla. Names that do not fit in one datagram are left out.
- The codec and the tokens are the module `query` of `orewyn-net`; the socket is in the binary, beside RCON.
- `cargo xtask query-record` records what vanilla answers, and a test compares orewyn's bytes with it.

## Consequences

A forged source gets at most the handshake answer, which is under 20 bytes. A stat goes only to who can read the answers to its address. A flood from many forged addresses can use up the budgets of honest ones for as long as it lasts, and costs no memory. A tool sees no plugin list and only one world.
