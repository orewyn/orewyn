# ADR-0536. Loopback is never locked out

## Context

RCON and the management protocol listen on loopback by default, and through an SSH tunnel every client is 127.0.0.1, so a lockout of loopback lets any local process keep the admin out.

## Decision

- Loopback is slowed, not refused. All of `127.0.0.0/8` and `::1` share one count. After five wrong passwords, RCON holds back the answer to each further wrong one for 1, 2, 4 and then 8 seconds. The connection keeps its places while it waits, also when the client closes it, so there are at most 4 guesses at once from one address before the password, and 16 in all. A right password is answered at once.
- The management protocol has no delay: its secret is 40 letters and digits. After five wrong secrets from loopback, further ones are logged at `debug`, not `warn`.
- Other addresses are refused after five wrong passwords for five minutes. One IPv6 `/64` is one address.
- A right password clears the count of its address.
- A full table forgets the address with the fewest failures first, and the oldest of those.

## Consequences

- A local process that holds every pending place of RCON can still make the admin's connection find none ([ADR-0405](ADR-0405-one-address-has-a-share-of-the-rcon-places.md)).
- A proxy on another machine is one address that can be refused.
- Ending another address's lockout through a full table takes five failures from each of 1024 addresses.
