# Clusters

This guide is for admins. The proxy mode is not finished (milestone 0.6.0): a proxy links its game instances, but players cannot join through it yet. To run a cluster that players can use today, put [Velocity](velocity.md) in front of standalone instances.

## Make the certificates

Each instance of a cluster has a name (1 to 63 of `a-z`, `0-9` and `-`), a role (proxy or game) and a certificate. One command makes the cluster CA, if the folder has none, and the certificates:

```sh
orewyn certs cluster-certs --proxy proxy-1 --game game-1 --game game-2
```

| File | What it is | Where it goes |
|---|---|---|
| `ca.pem` | The CA certificate | Every instance |
| `ca.key` | The CA key, which makes new certificates | Nowhere: keep it off the instances |
| `<name>.pem` | An instance's certificate | That instance |
| `<name>.key` | Its private key | That instance only |

Run the command again with the same folder to add an instance. It never overwrites a file. Certificates are valid for 365 days, or `--days <n>`; the CA for 10 years. Keys are created readable by their owner only (on Windows, restrict the folder yourself).

To replace a certificate before it expires, delete that instance's two files, run the command again, copy the new files and restart the instance. There is no revocation: if a key leaks, delete the whole folder, make a new CA and replace every certificate.

## Start the instances

`mode` in `orewyn.toml` says what an instance is: `standalone` (the default), `proxy` or `game`. Each instance of a cluster needs its name and its certificate folder.

A game instance runs worlds and plugins, takes no player connection, and accepts links from proxies on `cluster.listen`. The default listens on this machine only; for a proxy on another machine, give an address on the private network.

```toml
mode = "game"

[cluster]
name = "game-1"
certificates = "cluster-certs"
listen = "10.0.0.11:25566"
```

The normal binary runs every mode. To build one without the Java protocol code, for game instances only, run `cargo build --release -p orewyn --no-default-features --features instance` ([ADR i0550](../adr/i0550-game-build.md)). It refuses `standalone` and `proxy`.

A proxy runs no world and no plugin. It dials every game instance in `cluster.games`, and dials one again when its link ends.

```toml
mode = "proxy"

[cluster]
name = "proxy-1"
certificates = "cluster-certs"

[cluster.games]
game-1 = "10.0.0.11:25566"
game-2 = "10.0.0.12:25566"
```

The names must be the names in the certificates, and the role of each certificate must match the mode. A listener that a mode does not open cannot be switched on: `query` on a game instance, and `metrics`, `rcon`, `management`, `http` and `query` on a proxy.

## The link

Instances talk over TCP with mutual TLS 1.3. A game instance believes whoever its proxy signs for, so give a proxy certificate only to a proxy that you run. A proxy drops a player whose connection falls 32 MiB behind. Keep the link port on a private network. Instances of the current and the previous version of a release can talk to each other, so upgrade one instance at a time.

## Player identity

The proxy signs who each player is, and a game instance accepts each signed identity once ([ADR i0266](../adr/i0266-signed-player-identity.md)). Keep the clocks of the proxy and game hosts in step (NTP): an identity is refused when it is over 30 seconds old or over 5 seconds ahead. A game instance also accepts none for about 5 seconds after its start, so logins in that moment fail and the player has to try again.

A game instance logs `a player's identity is refused:` with the proxy's name and the reason, such as `token too old` or `token from the future: check the clocks`. It warns once for each link; later refusals on that link are at `debug`.
