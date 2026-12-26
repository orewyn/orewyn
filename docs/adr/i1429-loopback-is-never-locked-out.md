# i1429. Loopback is never locked out

Status: accepted

## Context

RCON and the management protocol refused an address for five minutes after five wrong passwords. Both listen on loopback by default, and the recommended way in from another machine is an SSH tunnel, so every client is then 127.0.0.1. Any local process or tunnel user could keep the admin out with five bad logins every five minutes (CWE-645). A right password did not clear the count, and a full table forgot the address that failed longest ago, so failures from many addresses cleared an older lockout.

## Decision

- **Loopback is slowed, not refused.** All of `127.0.0.0/8` and `::1` share one count, so that a local process gains nothing by changing its address. After five wrong passwords, RCON holds back the answer to each further wrong one for 1, 2, 4 and then 8 seconds. The connection keeps its places while it waits, also when the client closes it, so guesses are bounded by the places: at most 4 at once from one address before the password, and 16 in all. A right password is answered at once.
- **The management protocol has no delay.** Its secret is 40 letters and digits, which no number of tries finds. After five wrong secrets from loopback, further ones are logged at `debug` and not at `warn`.
- **Other addresses are refused as before**: five wrong passwords, five minutes, one IPv6 `/64` as one address.
- **A right password clears the count** of its address.
- **A full table forgets the address with the fewest failures first**, and the oldest of those, so a flood of single failures does not end a lockout.

## Consequences

- Wrong passwords from loopback no longer keep the admin out.
- A local process that holds every pending place of RCON can still make the admin's connection find none, as silent connections already can ([ADR i0668](i0668-one-address-has-a-share-of-the-rcon-places.md)).
- A proxy on another machine is one address that can still be refused.
- To end another address's lockout through a full table takes five failures from each of 1024 addresses.
