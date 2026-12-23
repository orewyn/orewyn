# 0470. The anti-cheat is one plugin with a self-learning layer

Status: accepted

## Context

The rules of [ADR 0151](0151-the-anticheat-as-sdk-plugins.md) and the prediction of [ADR 0460](0460-predictive-movement-checks.md) refuse what is not allowed or not possible. A cheat whose every action is legal passes both: aim assistance, click automation, scaffold building, x-ray, bots. It differs from honest play only in its pattern over time.

The owner asked on 2026-12-23 for a layer that goes a step beyond the prediction, and set what it must do: learn and develop by itself from real live player data as it is, identify odd behaviour such as packet oddities, highly repeated behaviour and item duplication, learn from known cheaters as cheaters, and come with real-user monitoring. The owner also decided that one plugin holds all features, and that the prediction stays.

A model that learns from live play learns from the cheaters in it too. A model that changes by itself cannot be checked once before a release. A plugin has no files, sockets, clocks, randomness or threads, a deadline for each call, and must give the same result in a replay ([plugins](../design/plugins.md), [security](../design/security.md)).

## Decision

The design is [anticheat-learning.md](../design/anticheat-learning.md). Its decisions:

- **One plugin for the whole anti-cheat.** The login gate, the client checks, the movement checks with their prediction, the learning and the monitoring are one SDK package with one plugin ID, and each feature is a setting. This replaces the three packages of [ADR 0151](0151-the-anticheat-as-sdk-plugins.md); its other decisions stand: SDK only, each check a pure function in its own module, every threshold a setting, no GPL code. The prediction of ADR 0460 is unchanged, and its recorded vanilla courses must pass against the one plugin. The learners (sketches, half-space trees, tree fitting and scoring) are a module of `orewyn-kit`.
- **What one plugin costs.** One set of permissions to approve, one scope (instance scope first, because the login gate needs it), and one fault domain: a trap in any feature restarts all of them. On a proxy only the features that need no world run.
- **The model learns on each cluster, from every player, as they play.** Nothing leaves the cluster and the plugin requests no network permission. A model trained elsewhere exists only as the seed generation that a package ships with.
- **Three learners for each family of behaviour.** A population model learns normal play with no labels; a baseline for each player notices a sudden change; a supervised model learns from the labels that live play produces: exact checks, probes and staff verdicts. Known cheaters fill a population of their own, and a window is scored by how common it is there against how common it is among trusted players.
- **Learning is guarded.** A window teaches with a trust weight (time played, risk level, no exact flag, a stable connection), each account and address has a cap, and the rarest share is trimmed. Only an exact source or a staff verdict makes a player a known cheater; the model's own score never does.
- **A new generation proves itself first.** It runs a day in shadow and goes live only if it still flags every anchor case, keeps the alert rate of trusted players within bounds, and has not drifted past a daily and a total bound. Staff can roll back, freeze and approve a new baseline.
- **What ships is the learning rule, so the rule is what the check tests.** One `xtask` command runs simulated populations with fixed seeds: clean, with cheaters from the first day, slow poisoning, a flood of accounts, a long run without staff, and an abrupt honest change.
- **Everything after feature extraction is integer arithmetic**, and a choice that needs chance uses a hash of its input. The same events give the same scores and the same generations in a replay.
- **Evidence, not single verdicts.** Window scores add up for each player and family, decay, and persist for the account.
- **The model raises suspicion and the rules convict.** Evidence maps to a risk level in a shared component, `anticheat:risk`. Rising risk tightens the exact checks, runs probes and alerts staff with reasons. A kick needs a second, independent source. No ban is automatic.
- **Packet oddities and repeated behaviour are families of their own.** Oddities come from the order of the client events and, later, from connection health that the edge reports in neutral terms, so that only the edge knows packets ([ADR 0006](0006-one-protocol-variant-behind-the-edge.md)). Alone, either reaches staff review at most.
- **Item duplication is identified exactly where it can be.** The instance owns every inventory ([ADR 0246](0246-the-instance-owns-every-inventory.md)), so a dupe is a bug of the instance or of a plugin. An item ledger proves one once the host offers item flow; until then the model learns the actions that come before a dupe. Removing items stays a staff decision.
- **It is built in phases**, starting with the move to one plugin, telemetry and monitoring, which need nothing new from the host.

Not decided here, and the owner's: whether players see a notice, the host changes for connection health, arrival times and item flow, the plugin's ID, the budgets, the strongest default response, what is kept and for how long, and whether a known cheater plays on for a while so that the model learns from them ([open decisions](../design/anticheat-learning.md#open-decisions-for-the-owner)).

## Consequences

- Cheats that no rule can name become visible, and a new cheat teaches the model once an exact test confirms it.
- A cluster's model is its own. A cheat cannot be tuned against it offline, and two clusters do not behave the same.
- A false kick rate cannot be shown before a cluster has the hours, so the model does not kick alone.
- A cluster where most players use the same cheat teaches the population model that cheat. The seed, the anchors and the exact checks remain, and the drift bound stops the learning.
- Every player is observed. Behaviour data is personal data: it stays in the cluster, has retention limits, and one command removes an account's data.
- The cost budget covers learning as well as scoring, and a bench scenario measures both.
- One copy at instance scope does the anti-cheat's work of a tick on one thread, and an admin can no longer run the gate on a proxy without installing the rest. Configs that name the three old IDs change.
- Each phase adds ADRs for what it decides in detail: the stored formats, the risk component, the edge's health figures, data and privacy.
