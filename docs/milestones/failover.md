# Milestone: failover

This is the prompt for the failover milestone. It follows the roadmap entry "Failure handling: move players from a failed instance. Highly available proxies". A windbreak keeps one bad storm from flattening the whole field.

Status: in progress. Built: one login state for two or more proxies ([ADR-0302](../adr/ADR-0302-the-newest-login-wins-across-proxies.md)), players of a lost game instance moving along a fallback order ([ADR-0301](../adr/ADR-0301-players-of-a-lost-instance-move.md)), a stopping proxy sending its players to another one ([ADR-0492](../adr/ADR-0492-a-stopping-proxy-transfers-its-players.md)), the drain of a game instance that stops ([ADR-0489](../adr/ADR-0489-a-stopping-instance-drains.md)), and a rolling upgrade of a whole cluster ([ADR-0303](../adr/ADR-0303-a-rolling-upgrade-goes-service-games-proxies.md)). Not built: restart guidance for service managers ([#282](https://github.com/orewyn/orewyn/issues/282)). Planned on 2026-12-21. Written before the milestones under it were built: see [how to use a planned prompt](../design/roadmap.md#planned-prompts).

---

You are a senior Rust engineer. You build the failover milestone of orewyn, on top of the cluster services milestone. Read `AGENTS.md`, `docs/design/`, the skills in `skills/` and the earlier milestone prompts first. The rules, checks and principles of earlier milestones still apply. This prompt adds to them and does not repeat them.

Goal of this milestone: when a game instance or a proxy dies, players are moved or can reconnect at once, and no saved data is damaged.

Project context:

- The failure table of [operations](../design/operations.md).

## Can start

- After the cluster services milestone.

## Scope

In scope:

- Health checks and lost-link detection. A fallback order and a holding world.
- Two or more proxies behind a load balancer, with shared player list and login state.
- Drain and rolling upgrade: stop an instance without dropping players.
- Restart policy guidance for service managers.

Out of scope:

- Recovering unsaved ticks of a dead instance. Sharding. A second cluster service: one service stays a single point of failure for joins and switches, and the guide says so.

## Design and rules

- A moved player loads from the last complete save. A partial save is never used.
- A dead instance's player data ownership expires by a lease before another takes it. The service checks the epoch of each write and refuses an old one, so a wrong clock cannot damage data. Time in which the service itself was down does not expire a lease.
- Two proxies never accept the same player twice. The cluster service decides.

## Shared and reused code

Reuse:

- The cluster test harness of the proxy milestone for every kill, hang and partition test; it must be able to pause an instance, not only kill it.
- Switching of the proxy milestone, the ownership epochs and outbox of cluster services, holding worlds as temporary worlds from templates (the temporary worlds milestone).
- The save at one tick boundary ([operations](../design/operations.md)).

Build for later:

- One health state for each instance, read by routing now and by the metrics endpoint and console of the operations milestone.
- Drain as one operation that a command, a signal and a rolling upgrade share; the update procedure of the API freeze milestone uses it.
- The failure table as a table of test cases, one for each row, that the stable release runs again.

## Testing

Integration tests assert what a client observes.

- Kill a game instance: its players reach the holding world. Kill a proxy: clients reconnect to the other.
- A rolling upgrade of two versions keeps players connected.
- Partition tests: a hung instance that returns cannot write stale data. Stop the cluster service: players in game stay, and new joins are refused with a reason.

## Benchmarks

- Time to move 500 players.

## Docs and decisions

- `docs/design/operations.md`, the cluster guide (deployment).
- Skills: none.
- `README.md`, `docs/README.md`, `docs/design/roadmap.md` (mark done when it is) and `cargo xtask docs`.
- An ADR for each decision.

## Acceptance criteria

- [ ] `cargo xtask check` passes.
- [ ] Each row of the failure table has a test.
- [ ] Docs, skills, ADRs and the glossary are updated as listed.

## How to work and report

1. ADR for leases. 2. Health and fallback. 3. Drain. 4. Proxy pair. 5. Failure tests.

Push each step to `main` as conventional commits; each commit passes `cargo xtask check`. Ask before you change the scope or the acceptance criteria. Report as in the overworld milestone.
