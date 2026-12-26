<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../../../../../docs/brand/orewyn-wordmark-on-dark.svg">
  <img alt="orewyn" src="../../../../../docs/brand/orewyn-wordmark-on-light.svg" width="160">
</picture>

# orewyn::net::link

Purpose: the link between two instances of one cluster. It moves opaque messages and knows no meaning of any of them: the proxy protocol (0.6.0), cluster services (0.6.2) and the proxy pair (0.6.3) put their own messages on it.

It does: TCP with mutual TLS 1.3, a handshake in which each side states the range of versions that it speaks, length framing with limits, bounded queues with backpressure, keep-alives and timeouts. It also makes the cluster certificates and signs and checks identity tokens. Decisions: [ADR 0193](../../../../../docs/adr/0193-the-link-crate.md) to [ADR 0163](../../../../../docs/adr/0163-signed-identity-tokens.md). Operator guide: [clusters](../../../../../docs/guides/clusters.md).

Public API:

- `certs::create_ca(dir)`, `certs::issue(dir, name, role, days)`: the cluster CA and one certificate for each instance.
- `Identity::load(dir, name)`: this instance's certificate, key and CA.
- `Versions { oldest, current }`: the range that one side speaks. The link uses the lower of the two current versions if both ranges hold it; otherwise both sides get `LinkError::Version`, which names both ranges ([ADR i1254](../../../../../docs/adr/i1254-the-link-speaks-back-to-the-last-release.md)).
- `connect(addr, &identity, peer_name, peer_role, versions, limits)` and `Listener::bind(addr, &identity, accepted_roles, versions, limits)`, then `accept()` and `Incoming::handshake()` in a task of its own. Both give a `Link`.
- `Link::peer()`, `Link::version()`, `Link::split()` into `LinkSender` (`send`, `try_send`) and `LinkReceiver` (`recv`).
- `identity.signer().sign(audience, payload, now)` and `token::ReplayGuard::verify(peer, token, now)`.
- `frame`, `handshake` and `token::parse`: the readers, public for the fuzz target `link_reader`.

A game instance, in short:

```rust,ignore
let identity = Identity::load(&dir, &name)?;
let listener = Listener::bind(addr, &identity, &[Role::Proxy], Versions::only(Version(1)), Limits::default()).await?;
// One guard for the whole instance, not one for each link.
let guard = Arc::new(Mutex::new(ReplayGuard::new(name, Window::default(), SystemTime::now())?));
loop {
    let incoming = listener.accept().await?;
    tasks.spawn(async move {
        let link = incoming.handshake().await?;
        // The first message is a token; `verify` it with `link.peer()`.
    });
}
```

Behaviour that a user must know:

- A message is 1 byte to `Limits::max_frame` (8 MiB by default).
- `send` waits while the queue is full; `try_send` returns `Full`, so a caller can disconnect a slow peer. A peer that takes nothing for `write_timeout` ends the link.
- A queued message is not a delivered one. A link that fails drops its queues.
- Dropping every `LinkSender` writes the queue out and closes that direction; `recv` on the other side then returns `None`. Dropping the `LinkReceiver` stops reading.
- Both ends should use the same `idle_timeout`.

Depends on no other orewyn crate; `cargo xtask check` enforces it.
