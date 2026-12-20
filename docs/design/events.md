# Events

In 0.0.1 there is no event bus. The edge produces only neutral facts: a player profile after login and a disconnect reason. The pipeline below comes in 0.0.4.

## The status ping in 0.0.2

0.0.2 has one event, `loam:status/ping`, raised when a client asks for the server list ([ADR 0030](../adr/0030-status-event-path.md), [ADR 0032](../adr/0032-status-event-fields.md)). It uses a small part of the pipeline: decide and resolve, in the tick.

- The edge sends a request to the kernel with the client's protocol, host name, port and address, the online count and the defaults. The kernel batches requests, up to 256 in each tick.
- A plugin that subscribes gets all pings of the tick in one call and returns one decision for each. A decision sets some of: `motd`, `version-name`, `protocol`, `online`, `max`, `sample`, `favicon`.
- The manifest declares the fields the plugin sets. Two plugins that set the same field stop the load. A decision for a field the plugin did not declare is dropped.
- The favicon must be a 64 x 64 PNG of at most 12 KiB. The MOTD, the version text and the sample have length limits.
- The edge waits one tick plus the hard deadline plus 30 ms. After that it answers with the defaults, so a hanging plugin costs one answer and never a joined player.

## Event pipeline

Handlers do not change events. Each handler returns decisions, and the host merges them. The result does not depend on handler order.

1. Decide: all handlers get the same read-only snapshot, in parallel. Side effects are not possible.
2. Resolve: the host merges the decisions with the merge rule of each field. The host sorts by plugin ID.
3. Apply: the host applies the result once.
4. React: handlers see the result and do side effects. They can queue new actions.

## Event state machine

Each event moves through fixed states: Raised, Deciding, Resolved, Applying, Reacting, Done. A cancelled event goes from Resolved to Done.

- Each state limits what handlers can do. In Deciding, handlers can only read. In Reacting, handlers cannot change the result.
- At Applying, the host checks each decision again against live state. A decision that is no longer valid fails. Example: two players take the same item in one batch; the second take fails.
- Apply can raise a child event. The child runs all its states before its parent continues. This matches the vanilla depth-first order.
- A chain of child events has a depth limit. Operators set it. The default is 16. Over the limit, the host cancels the child and logs it. Block-update chains in foundations follow the vanilla limit (max-chained-neighbor-updates).
- An event raised in Reacting runs after the current event chain completes, in the same tick.
- The host records each state change. The event inspector shows each decision, its plugin, its band, and why it won or lost.

## Decision kinds and bands

| Kind | Effect | Precedence |
|---|---|---|
| Allow | Removes cancels from lower bands. Admin band only. | 1 (highest) |
| Cancel | Stops the event | 2 |
| Override | Sets the final value. Modifiers do not apply. | 3 |
| Set | Replaces the base value. Modifiers still apply. | 4 |
| Modify | Add, then multiply, then clamp | 5 |

Each plugin declares a band: admin, protection, gameplay or cosmetic. The admin can move a plugin to another band. Bands break ties in the same kind. Bands never change the precedence of kinds.

Two decisions of the same kind on one field:

- Different bands: the higher band wins.
- Same band: a conflict. Manifests declare the fields that each plugin can set or override. At load, the host finds plugins in the same band that can set or override the same field. The load fails until the admin ranks them or moves one to another band.
- Thus a winner is always defined at run time. The host drops the losing decisions and shows them in the event inspector.
- Two decisions with the same value are not a conflict.
- Modifiers from all plugins always combine. Cancels do not conflict: one is sufficient.

A contract can split an ordered calculation into named stages. Example: damage has armour, enchantments, resistance and absorption stages. Each stage is a field with its own decisions.

The contract that defines an event sets a merge rule for each field:

| Merge rule | Field type | Result |
|---|---|---|
| Veto | Cancellation | Allow, then cancel, by precedence and band |
| Value | Numbers and single values (chat format, respawn point) | Override, then set, then modify. Ties: band, then admin rank. |
| Set operations | Collections (drops, chat recipients) | Add and remove. Remove wins. |
| Pipeline | Text transforms that need an order | Sequential, by band, then admin rank |

Other rules:

- Each field sets its timeout result. Fail closed: a timeout counts as a cancel. Fail open: a timeout counts as no decision.
- The host batches events of one type in each tick. One handler call can hold many events. Events apply in the order that they were raised.
- Decide calls run in parallel across plugins. One plugin copy handles its calls one at a time.
