# Milestone: external instances

This is the prompt for the external instances milestone. It follows the roadmap entry "External instances (Paper, vanilla). Velocity-compatible forwarding". The neighbouring plot is worked by someone else but shares the path.

Status: in progress. Built: external instances in the proxy config, the client side of the protocol in the proxy ([ADR-0296](../adr/ADR-0296-external-instances.md)), sending forwarding ([ADR-0297](../adr/ADR-0297-forwarding-to-external-instances.md)) and switching between orewyn and external instances ([ADR-0298](../adr/ADR-0298-switching-to-external-instances.md)), which a plugin of an external instance can ask for ([ADR-0484](../adr/ADR-0484-moves-on-the-bungeecord-channel.md)). Accepting forwarding was built before ([ADR-0121](../adr/ADR-0121-one-module-for-velocity-modern-forwarding.md)). Not built: the opt-in test and benchmark of this prompt. Planned on 2026-12-21. Written before the milestones under it were built: see [how to use a planned prompt](../design/roadmap.md#planned-prompts).

---

You are a senior Rust engineer. You build the external instances milestone of orewyn, on top of the proxy milestone. Read `AGENTS.md`, `docs/design/`, the skills in `skills/` and the earlier milestone prompts first. The rules, checks and principles of earlier milestones still apply. This prompt adds to them and does not repeat them.

Goal of this milestone: an orewyn proxy routes players to Paper or vanilla instances. Paper gets their real identity; vanilla cannot.

Project context:

- The proxy speaks the Java protocol to external instances. In Velocity's modern forwarding the instance asks with a login plugin request on `velocity:player_info`; the proxy answers with an HMAC-SHA256 and the forwarding version, address, UUID, name and profile properties ([Velocity docs](https://docs.papermc.io/velocity/player-information-forwarding)).
- Paper supports this natively. The vanilla server has no forwarding: behind a proxy it runs with `online-mode=false`, sees the proxy's address, and gives each player an offline UUID and no skin. Its player data is under that UUID.

## Can start

- After the proxy milestone.

## Scope

In scope:

- External instances in proxy config. The Java client side of the protocol in the proxy (the test client has codecs for that direction).
- Velocity modern forwarding to the instance, set for each external instance: `velocity` or `none` (vanilla).
- Accepting forwarding, so orewyn can sit behind a Velocity proxy. A standalone or proxy instance accepts it; a game instance speaks no Java protocol ([architecture](../design/architecture.md)).
- Switching between orewyn and external instances through the configuration state.

Out of scope:

- Protocol translation between versions. External instances must run the same Java version. Legacy (BungeeCord) forwarding.

## Design and rules

- The secret comes from a file or the environment, never a log. An instance that accepts forwarding refuses a login without a valid answer.
- The payload has no nonce or timestamp, so it is weaker than orewyn's own identity. The guide tells admins to let only the proxy reach an external instance; for `none` this is the only protection, and the start log warns.
- Entity and registry differences are handled by the reconfiguration, not by rewriting packets.
- The documentation does not give the byte layout. Read it from the Velocity source of the current release and write our own code: Velocity is GPL-3.0, orewyn is MIT.

## Shared and reused code

Reuse:

- The generated codecs of `orewyn-protocol` in the client direction, and `orewyn-net` for frames. `orewyn-testclient` shows the login flow, but it is a test crate: the proxy must not depend on it.
- Switching, the secret loading and the cluster test harness of the proxy milestone. The HMAC dependency that `orewyn-auth` has.

Build for later:

- The client side of the Java protocol as a module of `orewyn-edge`, the only product crate besides `orewyn-protocol` that may know Java packets ([ADR-0005](../adr/ADR-0005-one-protocol-variant-behind-the-edge.md)).
- One forwarding module that writes and checks the payload, so sending and accepting cannot differ. Its reader gets a fuzz target, which the security review milestone runs.
- One script that downloads and starts a pinned Paper, vanilla or Velocity: extend the Paper script of the performance pass and the vanilla download of `xtask`. The API freeze (migration guides) and stable release milestones use it.

## Testing

Integration tests assert what a client observes.

- A client joins a vanilla server through an orewyn proxy and moves to an orewyn instance and back (by hand or an opt-in test that downloads the jar).
- A wrong secret, a missing answer and a changed payload are refused. orewyn's own proxy and accepting side test each other in the checks; Paper and Velocity run in the opt-in test.

## Benchmarks

- Proxy cost for a forwarded player.

## Docs and decisions

- The cluster guide, `docs/design/operations.md`.
- Skills: none.
- `README.md`, `docs/README.md`, `docs/design/roadmap.md` (mark done when it is) and `cargo xtask docs`.
- An ADR for each decision.

## Acceptance criteria

- [ ] `cargo xtask check` passes.
- [ ] Paper (with the real UUID and skin) and vanilla (with an offline identity) work behind orewyn, and orewyn works behind Velocity.
- [ ] Docs, skills, ADRs and the glossary are updated as listed.

## How to work and report

1. ADR. 2. Forwarding accept. 3. Client side and forwarding send. 4. Switching.

Push each step to `main` as conventional commits; each commit passes `cargo xtask check`. Ask before you change the scope or the acceptance criteria. Report as in the overworld milestone.

## Decisions on the planning questions

The planner made these choices on 2026-12-21; each stands unless the owner changes it.

1. orewyn also accepts forwarding from Velocity, because "compatible" is most useful in both directions.
