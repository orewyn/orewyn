# Milestone: cluster services

This is the prompt for the cluster services milestone. It follows the roadmap entry "Cluster services: player data, chat across the cluster". Every plot draws from the same well.

Status: in progress. Built: the service instance mode, which game instances link to, and its storage ([ADR-0299](../adr/ADR-0299-service-instance-and-its-storage.md)), and the outbox of the game instances ([ADR-0300](../adr/ADR-0300-outbox.md)), and claims that give a player's data one writer ([ADR-0457](../adr/ADR-0457-the-service-hands-a-key-to-one-instance.md)), and operators and bans across the game instances ([ADR-0468](../adr/ADR-0468-the-cluster-shares-bans-and-operators.md)), and player data with inventory and position ([ADR-0458](../adr/ADR-0458-a-game-instance-holds-its-players.md)), and one player list for the game instances of a proxy ([ADR-0470](../adr/ADR-0470-one-player-list-for-a-proxy.md)), and cluster-scope contracts for plugins ([ADR-0455](../adr/ADR-0455-cluster-providers-run-on-the-service-instance.md)), and advancements and statistics with the player data ([ADR-0459](../adr/ADR-0459-advancements-and-statistics-in-the-player-file.md)), and chat through the service instance ([ADR-0473](../adr/ADR-0473-chat-goes-through-the-service-instance.md)). And private messages across instances ([ADR-0483](../adr/ADR-0483-private-messages-across-instances.md)). Planned on 2026-12-21. Written before the milestones under it were built: see [how to use a planned prompt](../design/roadmap.md#planned-prompts).

---

You are a senior Rust engineer. You build the cluster services milestone of orewyn, on top of the external instances milestone. Read `AGENTS.md`, `docs/design/`, the skills in `skills/` and the earlier milestone prompts first. The rules, checks and principles of earlier milestones still apply. This prompt adds to them and does not repeat them.

Goal of this milestone: players keep their data when they change instance, chat reaches the whole cluster, and plugins share state across instances.

Project context:

- The design has cluster-scope contracts that answer at a later tick, and an outbox with sequence IDs ([operations](../design/operations.md), [plugins](../design/plugins.md)).

## Can start

- After the proxy milestone. It does not need external instances. Cluster chat also needs chat and commands, and player data needs advancements.

## Scope

In scope:

- A fourth instance mode, `mode = "service"`, beside those of the proxy milestone, with a storage behind the engine contract `orewyn:service-storage`; the first provider is `sqlite:storage`, one embedded database file. Built.
- Player data (inventory, position, advancements, statistics) in the service, with ownership handed over on a switch.
- Cluster chat (through the service instance, [ADR-0473](../adr/ADR-0473-chat-goes-through-the-service-instance.md): a proxy plugin does not see chat), private messages, the player list, ops and bans.
- Cluster-scope contracts for plugins, with async results as events, and the manifest permission `cluster-services`. The provider runs on the service instance, under the role `service` ([ADR-0455](../adr/ADR-0455-cluster-providers-run-on-the-service-instance.md)). Built.
- The outbox. Built.

Out of scope:

- Highly available storage. A network database provider beyond the contract.

## Design and rules

- A player's data has one writer at a time. A switch completes the save before the next instance loads it.
- An outage returns errors to callers; the game continues. A player who joins or switches during an outage is refused with a reason: loading empty data would lose the inventory.
- Replay records the results of cluster calls ([plugins](../design/plugins.md)).
- An external instance keeps its own player data.
- A repeated write has no effect.

## Shared and reused code

Reuse:

- The link, certificates and cluster test harness of the proxy milestone.
- The vanilla player data, statistics and advancement formats of the milestones for blocks and players and for advancements. The service stores those bytes and does not define a new format.
- `orewyn-witgen` and the dynamic contracts of the host ([ADR-0075](../adr/ADR-0075-dynamic-contracts-in-the-host.md)) for cluster-scope contracts. The chat events, commands and ban files of the chat and commands milestone.

Build for later:

- One player-data contract with two providers: the local files that a standalone instance uses, and the cluster service. One conformance suite runs on both, and on any later database provider.
- The outbox as its own module with a public API: every cluster write goes through it, in the failover milestone also after a failover.
- Ownership as an epoch number on each write, from the start, so that the failover milestone adds leases without a storage change.

## Testing

Integration tests assert what a client observes.

- Change instance with a full inventory: nothing is lost or copied, also when the source instance is killed mid-switch.
- Chat crosses instances. Stop the service: play goes on, writes arrive after restart, once.

## Benchmarks

- `cluster-chat` and `player-switch`.

## Docs and decisions

- `docs/design/operations.md`, `docs/design/architecture.md` (the service instance), `docs/glossary.md`, the cluster guide, `docs/guides/sdk/` (cluster contracts).
- Skills: `orewyn-contracts`, a new section or skill for cluster scope.
- `README.md`, `docs/README.md`, `docs/design/roadmap.md` (mark done when it is) and `cargo xtask docs`.
- An ADR for each decision.

## Acceptance criteria

- [ ] `cargo xtask check` passes.
- [ ] Player data and chat work across three instances.
- [ ] No test can copy an item by switching.
- [ ] Docs, skills, ADRs and the glossary are updated as listed.

## How to work and report

1. ADRs: ownership, storage. 2. Service and outbox. 3. Player data. 4. Chat. 5. Plugin contracts.

Push each step to `main` as conventional commits; each commit passes `cargo xtask check`. Ask before you change the scope or the acceptance criteria. Report as in the overworld milestone.

## Decisions on the planning questions

The planner made these choices on 2026-12-21; each stands unless the owner changes it.

1. The first storage is embedded, so a small cluster needs no database server. Say if you want a named database first.
