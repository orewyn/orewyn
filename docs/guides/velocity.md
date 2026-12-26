# orewyn behind a Velocity proxy

An orewyn instance can accept players from [Velocity](https://docs.papermc.io/velocity/) with its "modern" player information forwarding. The proxy checks each player and tells the instance their address, UUID, name and skin ([ADR-0122](../adr/ADR-0122-accepting-forwarding-in-a-standalone-instance.md)).

The proxy must speak the same Java version as orewyn. orewyn's payload writer is checked against a running Paper server, but its reader is tested against that writer only, not yet against a running Velocity.

For the other direction, an orewyn proxy in front of Paper servers, see [external instances](clusters.md#external-instances).

## Set up

1. In `velocity.toml`, set `player-info-forwarding-mode = "modern"`, add the instance under `[servers]` and name it in `try`.
2. Give the instance the secret in Velocity's `forwarding.secret`. Copy the file, or set the environment variable `OREWYN_FORWARDING_SECRET`, which wins over the file. The secret needs at least 12 bytes, as the one Velocity generates has; the instance does not start with a shorter one.
3. In `orewyn.toml`:

   ```toml
   bind = "127.0.0.1"   # or a private network address
   [forwarding]
   mode = "velocity"
   secret-file = "forwarding.secret"
   ```

4. Start the instance. The log says `Velocity forwarding is on`.

## What changes

- Only the proxy can log players in. A client that connects directly reads "This server accepts players only through its proxy"; the log says why. The server list ping still answers anyone.
- `online-mode` has no effect. Set it on the proxy.
- `max-connections-per-address` is not applied, because every player comes from the proxy's address.
- The secret is never logged.

## Keep the port private

Let only the proxy reach the instance: bind to a loopback or private address, or use a firewall. The link is not encrypted, and the forwarded data has no nonce or timestamp, so whoever can read it can send it again and log in as that player. Anyone who knows the secret can log in as anyone.
