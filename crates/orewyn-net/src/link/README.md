<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../../../../docs/brand/orewyn-wordmark-on-dark.svg">
  <img alt="Orewyn" src="../../../../docs/brand/orewyn-wordmark-on-light.svg" width="160">
</picture>

# orewyn::net::link

Purpose: the link between two instances of one cluster. It moves opaque messages and knows no meaning of any of them: the proxy protocol, cluster services and the proxy pair put their own messages on it.

It does: TCP with mutual TLS 1.3, a handshake in which each side states the range of versions that it speaks, length framing with limits, bounded queues with backpressure, keep-alives and timeouts. It also makes the cluster certificates, takes one certificate back with a revocation list, and signs and checks identity tokens. Decisions: [ADR-0145](../../../../docs/adr/ADR-0145-the-link-crate.md) to [ADR-0119](../../../../docs/adr/ADR-0119-signed-identity-tokens.md). Operator guide: [clusters](../../../../docs/guides/clusters.md).

Public API:

- `certs::create_ca(dir)`, `certs::issue(dir, name, role, days)`: the cluster CA and one certificate for each instance. A link opens only while the CA is within its dates, and no certificate ends after it ([ADR-3274](../../../../docs/adr/ADR-3274-a-cluster-ca-counts-only-within-its-dates.md)).
- `certs::revoke(dir, name)`: puts a certificate on the list in `crl.pem` ([ADR-3275](../../../../docs/adr/ADR-3275-a-cluster-revocation-list.md)).
- `Identity::load(dir, name)`: this instance's certificate, key, CA and revocation list. Spawn `Identity::follow_revocations(every)` to take a new list while it runs.
- `RevocationList::from_pem`: the reader of `crl.pem`, public for the fuzz target.
- `Versions { oldest, current }`: the range that one side speaks. The link uses the lower of the two current versions if both ranges hold it; otherwise both sides get `LinkError::Version`, which names both ranges ([ADR-0498](../../../../docs/adr/ADR-0498-the-link-speaks-back-to-the-last-release.md)).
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

- One address holds at most `Limits::max_pending_per_address` (4) of the `Limits::max_pending` (16) handshakes; `accept` closes a connection over that share.
- A message is 1 byte to `Limits::max_frame` (8 MiB by default).
- `send` waits while the queue is full; `try_send` returns `Full`, so a caller can disconnect a slow peer. A peer that takes nothing for `write_timeout` ends the link.
- Messages that wait in the send queue are joined into writes of 16 KiB, one TLS record each. The link flushes when the queue is empty, so a lone message goes out at once.
- `send` and `try_send` take anything that becomes `Bytes`. A clone of `Bytes` shares its buffer, so one message to many links is not copied for each.
- `recv` gives `Bytes`. A message of 16 KiB or more shares the read buffer; a shorter one is copied out, so that a waiting message cannot keep a large buffer alive.
- A queued message is not a delivered one. A link that fails drops its queues.
- Dropping every `LinkSender` writes the queue out and closes that direction; `recv` on the other side then returns `None`. Dropping the `LinkReceiver` stops reading.
- Both ends should use the same `idle_timeout`.

Depends on no other Orewyn crate, and on no module of `orewyn` but `net`; `cargo xtask check` enforces it.
