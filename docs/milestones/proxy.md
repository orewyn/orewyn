# Milestone: proxy

This is the prompt for the proxy milestone. It follows the roadmap entry "Proxy instance mode. Internal protocol with mTLS and signed identity". The gate is the one way in, and it knows who passes.

Status: in progress. Planned on 2026-12-21, before the milestones under it were built: see [how to use a planned prompt](../design/roadmap.md#planned-prompts). Built: the link and the certificates, and the `mode` key, with which a proxy links its game instances ([ADR-0290](../adr/ADR-0290-instance-modes.md)), the game build without the Java protocol ([ADR-0385](../adr/ADR-0385-game-build.md)), and the messages between a proxy and a game instance ([ADR-0291](../adr/ADR-0291-messages-on-the-link.md)), with a signed player identity in them ([ADR-0292](../adr/ADR-0292-signed-player-identity.md)), and the client view in the proxy, so players join through it ([ADR-0293](../adr/ADR-0293-the-client-view-in-the-proxy.md)), and switching a player between game instances without a reconnect, with the `instance` command ([ADR-0294](../adr/ADR-0294-switching-instances.md)), and plugin roles, with proxy plugins that check and route logins ([ADR-0295](../adr/ADR-0295-plugins-on-a-proxy.md)), and plugins that move a player in play, with cookies ([ADR-0415](../adr/ADR-0415-plugins-move-players.md)). The crates that this prompt names are now modules of `orewyn` ([ADR-0312](../adr/ADR-0312-four-crates.md)).

---

You are a senior Rust engineer. You build the proxy milestone of orewyn, on top of the performance pass milestone. Read `AGENTS.md`, `docs/design/`, the skills in `skills/` and the earlier milestone prompts first. The rules, checks and principles of earlier milestones still apply. This prompt adds to them and does not repeat them.

Goal of this milestone: a proxy instance holds the client connections and routes players to one or more game instances that run no Minecraft protocol code.

Project context:

- The design: [architecture](../design/architecture.md), [operations](../design/operations.md). Today the edge runs inside the game instance and talks to the kernel through bounded queues ([ADR-0027](../adr/ADR-0027-tick-loop-and-channels.md)).

## Can start

- After the performance pass milestone. The protocol design can start earlier; no code before the neutral model is stable.

## Scope

In scope:

- `mode = "proxy" | "game" | "standalone"` in config; standalone stays the default.
- The internal protocol: the `orewyn-model` messages over TCP with mTLS, a version handshake that accepts the current and previous version, backpressure and limits.
- Signed player identity with nonce and timestamp.
- The proxy holds the client view: entity ID map, loaded chunks, encoded packet cache.
- Routing to a game instance and switching a player between instances without a reconnect.
- Plugin roles `proxy` and `game`: the manifest already parses them, and now they decide where a plugin loads. Proxy plugins do routing and login checks.
- A command to make cluster certificates.

Out of scope:

- External instances, cluster services, failover (each has its own milestone), sharding.

## Design and rules

- Game instances accept links only from proxies of the same cluster, and refuse an old or repeated signature.
- One edge code path: standalone and proxy differ only in the transport to the kernel.
- Movement validation stays on the game instance, with the client's sequence numbers forwarded.
- Every length on the link has a limit; the reader has a fuzz target.

## Shared and reused code

Reuse:

- `orewyn-model` for every message. `link.rs` is the seam: the link is a second transport behind it. `recorded.rs` already has the inputs in serialisable form; extend it, do not write a second set of message types.
- The chunk bytes of `orewyn_shared::world::codec` for chunks on the link.
- `Role` in `orewyn-plugin`, which already parses `roles`.
- `orewyn::tools::bench::Swarm`, `orewyn-testclient` and the instance child process of `orewyn-bench` ([ADR-0047](../adr/ADR-0047-the-instance-runs-as-a-child-process.md)).

Build for later:

- A link crate that knows no message meaning: mTLS, version handshake, framing, limits, backpressure. The cluster service of the cluster services milestone and the proxy pair of failover use the same link.
- One signed-token module (key, nonce, timestamp, replay window), apart from the edge.
- A cluster test harness that starts N instances of any mode, cuts, delays or kills one, and gives clients to assert with: the external instances, cluster services, failover, security review and stable release milestones use it.

## Testing

Integration tests assert what a client observes.

- A client joins through a proxy and plays; a plugin moves it to a second instance and back.
- A link without a valid certificate, and a replayed identity, are refused.
- Two protocol versions interoperate. This milestone has no earlier version, so the test builds a second version of the handshake and one message. From the external instances milestone on, it uses the messages of the last release.

## Benchmarks

- The player scenarios through a proxy: report proxy CPU, memory and added latency.

## Docs and decisions

- `docs/design/operations.md`, `docs/design/architecture.md`, a cluster guide, `docs/glossary.md`.
- Skills: `orewyn-plugin-start` (roles).
- `README.md`, `docs/README.md`, `docs/design/roadmap.md` (mark done when it is) and `cargo xtask docs`.
- An ADR for each decision.

## Acceptance criteria

- [ ] `cargo xtask check` passes.
- [ ] One proxy and two game instances serve vanilla clients.
- [ ] Standalone behaves as before.
- [ ] Added latency and cost are published.
- [ ] Docs, skills, ADRs and the glossary are updated as listed.

## How to work and report

1. ADRs: transport, encoding, identity. 2. The link. 3. Proxy view. 4. Switching. 5. Proxy plugins.

Push each step to `main` as conventional commits; each commit passes `cargo xtask check`. Ask before you change the scope or the acceptance criteria. Report as in the overworld milestone.
