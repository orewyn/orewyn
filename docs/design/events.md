# Events

The [event pipeline milestone](../milestones/event-pipeline.md) built the pipeline below. The merge rules of each event are in sidecar files ([ADR-0035](../adr/ADR-0035-the-sidecar-event-file.md)); the host events and their fields are in [the reference](../reference/events.md). Admins: see [the events guide](../guides/events.md).

## The status ping

`orewyn:status/ping` is raised when a client asks for the server list ([ADR-0027](../adr/ADR-0027-tick-loop-and-channels.md), [ADR-0029](../adr/ADR-0029-status-event-fields.md)). It runs through the whole pipeline. `sample` is a set-operations field: plugins add and remove lines ([ADR-0045](../adr/ADR-0045-the-sample-merge-rule.md)), and a sample that they empty is shown empty, not as the default. `online` and `max` also accept Modify.

- The edge sends a request to the kernel with the client's protocol, host name, port and address, the online count and the defaults. The kernel batches requests, up to 256 in each tick.
- A plugin that subscribes gets all pings of the tick in one call and returns one decision for each. A decision sets some of: `motd`, `version-name`, `protocol`, `online`, `max`, `sample`, `favicon`.
- The manifest declares the fields and kinds of decision the plugin returns. Two plugins in one band that use one kind on one field stop the load unless `events.rank` orders them. A decision that the plugin did not declare is dropped.
- The favicon must be a 64 x 64 PNG of at most 12 KiB. The MOTD, the version text and the sample have length limits.
- The edge waits one tick plus the hard deadline plus 30 ms. After that it answers with the defaults, so a hanging plugin costs one answer and never a joined player. A tick waits for a decision at most the hard deadline ([plugins](plugins.md#plugin-time-limits)).

## Interaction and payload events

A plugin sees what a client does with its hands and channels, in the order of the client's packets (`seq`) and with the arrival of each inside its tick ([ADR-0486](../adr/ADR-0486-client-events-carry-their-arrival.md)): `orewyn:player/swing`, `dig` (start, abort, finish), `use-on-block` (how a client places a block), `use-item`, `held-slot` and `payload` ([ADR-0098](../adr/ADR-0098-interaction-and-payload-events.md)). A plugin can cancel a drop, a pickup, a meal and lost durability with `orewyn:player/drop-item`, `pickup-item`, `consume-item` and `damage-item` ([ADR-0361](../adr/ADR-0361-item-events-hold-the-act-back.md)); arrows and tridents are included ([ADR-0423](../adr/ADR-0423-arrows-and-tridents-raise-the-item-events.md)). A plugin hears of every item that is made, destroyed or moved between owners, with its cause, through `orewyn:world/item-flow`: the host counts the owners at the end of each tick while a plugin listens ([ADR-0487](../adr/ADR-0487-item-flow-is-a-count-of-the-owners.md)). A plugin can cancel a status effect that a player is about to get or lose, and change its level and time, with `orewyn:player/effect-change` ([ADR-0437](../adr/ADR-0437-effect-changes-wait-for-plugins.md)). A plugin hears which movement keys a player holds with `orewyn:player/input`, and reads them with `host:clients/read` `held-keys` ([ADR-3729](../adr/ADR-3729-plugins-hear-the-held-movement-keys.md)). A plugin hears a player sneak, sprint, jump or change its settings, and can cancel a glide, a flight, a hand swap, a teleport and a game mode change with `orewyn:player/toggle-glide`, `toggle-flight`, `swap-hands`, `teleport` and `game-mode` ([ADR-0360](../adr/ADR-0360-player-change-events.md)). A plugin hears what a player did, after it happened, with `orewyn:player/used`, `crafted`, `dropped`, `picked-up`, `mined`, `broke`, `interacted`, `fell`, `hurt`, `hit`, `died` and `quit` ([ADR-1619](../adr/ADR-1619-plugins-hear-what-a-player-did.md)); a stop of the instance raises `quit` for each player who is online ([ADR-3192](../adr/ADR-3192-a-stop-raises-quit.md)). A plugin hears every velocity that the server gives a player's own client with `orewyn:player/push` ([ADR-0460](../adr/ADR-0460-plugins-hear-pushes.md)). A plugin can cancel a break or a placement and change the drops with `orewyn:player/break-block` and `place-block` ([ADR-0358](../adr/ADR-0358-break-and-place-events-hold-the-act-back.md)). A plugin can cancel what a bucket, flint and steel or a fire charge changes with `orewyn:player/use-bucket` and `ignite` ([ADR-0426](../adr/ADR-0426-bucket-and-ignite-events.md)). A plugin decides what an item does to a block, after the block's own use, with `orewyn:player/use-item-on-block` ([ADR-3405](../adr/ADR-3405-an-item-use-on-a-block-comes-after-the-blocks-own.md)). A subscription to it can name its `items` and its `blocks`, and then hears of a use of one of those items on one of those blocks alone ([ADR-3586](../adr/ADR-3586-a-subscription-names-the-items-it-hears-of.md), [ADR-3633](../adr/ADR-3633-a-subscription-names-the-blocks-it-hears-of.md)). A plugin can cancel a wake that the player asked for and a new respawn point with `orewyn:player/wake` and `respawn-point` ([ADR-0419](../adr/ADR-0419-plugins-decide-sleep.md), [ADR-3589](../adr/ADR-3589-contracts-name-only-what-orewyn-raises.md)). A plugin can cancel a death or a respawn, keep the inventory of the dead or bring a player back in another world with `orewyn:player/death` and `respawn` ([ADR-0436](../adr/ADR-0436-plugins-decide-death-and-respawn.md)). A plugin can cancel a travel through a portal or change its target with `orewyn:player/portal` ([ADR-0244](../adr/ADR-0244-plugins-decide-portal-travel.md)). A plugin can cancel a hit or a use of any player or entity, armour stands, item frames and interaction entities included, with `orewyn:player/attack` and `interact-entity` ([ADR-0435](../adr/ADR-0435-hit-and-use-events-name-any-entity.md)). A plugin can change or cancel a blow on a mob and its death with `orewyn:world/entity-damage` and `entity-death` ([ADR-0516](../adr/ADR-0516-plugins-hear-the-damage-of-mobs.md)). A plugin hears of each lightning bolt before it comes down and can cancel it with `orewyn:world/lightning-strike` ([ADR-0433](../adr/ADR-0433-plugins-decide-lightning-strikes.md)), or make its bolt harmless ([ADR-3708](../adr/ADR-3708-plugins-make-lightning-harmless.md)). A plugin can cancel `dig`, `use-on-block` and `use-item`, and what blocks do by themselves: `orewyn:block/flow`, `spread` and `grow` ([ADR-0209](../adr/ADR-0209-block-events-and-fluid-ticks.md)), and `burn`, `ignite`, `fade`, `form`, `decay` and `piston` ([ADR-0359](../adr/ADR-0359-world-block-events.md)). `orewyn:block/explode` is raised once for each block that an [explosion](worlds.md#explosions-and-tnt) takes; a cancel keeps that block and does not change the damage ([ADR-0271](../adr/ADR-0271-explosions.md)). A dig or a placement that nothing cancels changes the world in the Apply state ([worlds](worlds.md#block-changes)). The client gets the changed blocks and then the acknowledgement as soon as the change is applied ([between ticks](#between-ticks)); a cancelled one gets the true blocks back ([ADR-0147](../adr/ADR-0147-block-changes-apply-in-the-kernel.md)).

A plugin hears every click and step through `interact`, which the SDK makes from `swing`, `dig`, `use-on-block`, `use-item` and `step-on-block`, and can cancel a swing, a switch of the held slot, a step onto a plate, a tripwire or farmland, the text of a sign, a book, taking the book of a lectern, an enchantment and a change of experience ([ADR-0580](../adr/ADR-0580-interact-and-more-player-acts.md)). A plugin can cancel or change the name that a player types at an anvil with `orewyn:player/rename-item`; until the answer the anvil makes nothing, and its `cancel` is closed, so a check that times out or traps refuses the name ([ADR-3522](../adr/ADR-3522-plugins-check-the-names-typed-at-anvils.md)). A plugin can refuse the texts on a stack that a creative client puts or drops with `orewyn:player/creative-text`; its `cancel` is closed ([ADR-3523](../adr/ADR-3523-plugins-check-the-texts-of-creative-items.md)).

A moderator can cancel a text that a player types for another plugin, with `orewyn:player/menu-text`, `dialog-answer` and `sign-answer`. The plugin that asked does not hear it; `orewyn:player/answer-refused` tells it, so that it can ask again ([ADR-3524](../adr/ADR-3524-a-moderator-refuses-text-that-another-plugin-asked-for.md)). A moderator can cancel `orewyn:player/custom-click` too, whose payload the client writes; no plugin asked for it, so none is told ([ADR-3559](../adr/ADR-3559-a-moderator-refuses-a-custom-click.md)).

A plugin hears what a player does with entities and projectiles and can cancel each act: `orewyn:player/leash-entity` and `unleash-entity`, `shear-entity` (which can change the `drops`), `fish` (cast and reel, with the `catch` and the `experience`), `shoot` (with the `speed`), `edit-stand`, `break-hanging`, `place-hanging` and `orewyn:world/projectile-hit` ([ADR-0581](../adr/ADR-0581-acts-on-entities-and-projectiles-are-held-back.md)). `break-hanging` and `edit-stand` are raised for what a player shot or lit too ([ADR-2869](../adr/ADR-2869-hanging-entities-break-as-in-vanilla.md)). `orewyn:world/break-entity` asks about a frame, painting or armour stand that no online player breaks ([ADR-3136](../adr/ADR-3136-plugins-keep-hanging-entities-that-no-player-breaks.md)), and about a boat, minecart or end crystal that an explosion harms ([ADR-3137](../adr/ADR-3137-plugins-keep-vehicles-and-crystals-from-explosions.md)). A plugin that runs fishing puts its own bites on the line ([ADR-0583](../adr/ADR-0583-plugins-run-fishing.md)).

`orewyn:player/connection` is no act of the client but figures about its connection, at most once a tick for each player, after the other client events of that tick ([ADR-0485](../adr/ADR-0485-connection-health.md)).

## Between ticks

An action of a client raises its events when it arrives: between two ticks, or between two steps of a running tick. So do joins, leaves, client changes and console lines, in order with the actions. What a step raises is posted when the step ends. The changes that plugins ask for in those events apply then too. Such an event carries the number of the tick that last began. Logins, status requests, exertion events and plugin console commands wait for the next tick ([ADR-0582](../adr/ADR-0582-actions-apply-when-they-arrive.md), [ADR-0683](../adr/ADR-0683-player-events-apply-when-they-arrive.md)).

A plugin's writes, raised events and log lines leave it when its handler makes them, through `orewyn:plugin/send` ([ADR-1989](../adr/ADR-1989-plugins-send-changes-when-made.md)). The kernel takes what waits at the start of a tick, between two steps, before it sends its packets and between two ticks. An event that a handler raises while the tick no longer waits for it runs in the next tick.

## The tick

`orewyn:instance/tick` is the tick ([ADR-1990](../adr/ADR-1990-the-tick-is-an-event.md)). A plugin hears it only if it subscribes: `[events."orewyn:instance/tick"]` in the manifest, or a tick system in its code, which `#[orewyn::tick]` makes. A query subscribes to nothing. The queries of a plugin are in each call that it does get. A subscription with `when = "players-online"` hears the tick only while a player is online, or in a tick in which the plugin is called for something else ([ADR-4111](../adr/ADR-4111-a-subscription-to-the-tick-can-sleep-while-nobody-is-online.md)).

The event has no field, so there is nothing to decide. It carries the number of the tick and how many ticks it stands for. It is not raised through the pipeline below. It has a fixed place: it is in the call that a plugin gets at the end of the tick, after the events of the tick have run and the worlds have stepped, and the plugin handles it after the world events, messages and held reactions of that call. So a tick system sees what the plugin's handlers of this tick kept.

An inbox holds one tick event at most. A plugin that is paused, or whose late handler still runs, is behind: each later tick adds itself to the event that waits. When the plugin takes it, it gets one event with the number of the latest tick and the count of all the ticks since the last one that it heard.

## Event pipeline

Handlers do not change events. Each handler returns decisions, and the host merges them. The result does not depend on handler order.

1. Decide: all handlers get the same read-only snapshot. A call that writes, raises an event or calls a contract function that is not read-only gets an error at that call ([ADR-0041](../adr/ADR-0041-read-only-calls-in-decide.md)).
2. Resolve: the host merges the decisions with the merge rule of each field. The sort key is kind, band, `events.rank`, plugin ID ([ADR-0036](../adr/ADR-0036-the-merge-sort-key.md)).
3. Apply: the host applies the result once.
4. React: handlers see the result and do side effects. They can queue new actions.

## Event state machine

Each event moves through fixed states: Raised, Deciding, Resolved, Applying, Reacting, Done. A cancelled event goes from Resolved to Done.

- Each state limits what handlers can do. In Deciding, handlers can only read. In Reacting, handlers cannot change the result.
- At Applying, the host checks each decision again against live state. A decision that is no longer valid fails. Example: two players take the same item in one batch; the second take fails.
- Apply can raise a child event. The child runs all its states before its parent continues. This matches the vanilla depth-first order.
- A chain of child events has a depth limit. Operators set it. The default is 16. Over the limit, the host cancels the child and logs it. Block-update chains in plugins follow the vanilla limit (max-chained-neighbor-updates).
- An event raised in Reacting runs after the current event chain completes, in the same tick, in generations. Events that the handlers of one generation raise form the next. After `events.max-child-depth` generations the rest wait for the next tick and the inspector says so ([ADR-0040](../adr/ADR-0040-react-generations.md)).
- A chain cut by the depth limit goes from Raised straight to Done. The log names the chain.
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
- Same band: a conflict. Manifests declare the fields that each plugin can set or override. At load, the host finds plugins in the same band that can set or override the same field. The load fails until the admin ranks them or moves one to another band. Two subscriptions whose `items` have nothing in common never decide the same event, so they are no conflict.
- Thus a winner is always defined at run time. The host drops the losing decisions and shows them in the event inspector.
- Two decisions with the same value are not a conflict.
- Modifiers from all plugins always combine. Cancels do not conflict: one is sufficient.

A contract can split an ordered calculation into named stages. Example: damage has armour, enchantments, resistance and absorption stages. Each stage is a field with its own decisions. The kernel's combat rules already split a hit this way: a field is an input of a stage (armour points, toughness, resistance level, protection points, absorption), and the arithmetic runs after the decisions ([ADR-0166](../adr/ADR-0166-pure-combat-rules.md)). `orewyn:player/damage` carries these fields in thousandths, and `resistance` as a level ([ADR-0266](../adr/ADR-0266-melee-damage-is-a-kernel-pipeline-with-stage-events.md)). Melee between players raises it, and so does what else hurts a player, such as an explosion, a thrown snowball, an arrow or the landing of an ender pearl.

The contract that defines an event sets a merge rule for each field:

| Merge rule | Field type | Result |
|---|---|---|
| Veto | Cancellation | Allow, then cancel, by precedence and band |
| Value | Numbers and single values (chat format, respawn point) | Override, then set, then modify. Ties: band, then admin rank. |
| Set operations | Collections (drops, chat recipients) | Add and remove. Remove wins. |
| Pipeline | Text transforms that need an order | Sequential, by band, then admin rank |

Other rules:

- Each field sets its timeout result. Fail closed: a timeout counts as a cancel. Fail open: a timeout counts as no decision.
- A plugin can need more than the field gives: with `closed = true` on its subscription the event is cancelled whenever that plugin gives no valid answer ([ADR-3521](../adr/ADR-3521-a-required-check-refuses-what-it-did-not-answer-about.md)). A trap, a missed hard deadline, an answer without the event's decisions and a dropped decision all count. No Allow lifts this cancel. A line of the console, of RCON or of a function is not cancelled for it, and neither is a command of a player with no free text ([ADR-3525](../adr/ADR-3525-commands-without-free-text-need-no-answer.md)).
- Each event with typed text has a `reason` field. The host tells it to the player when the event is cancelled ([ADR-3526](../adr/ADR-3526-one-handler-moderates-every-typed-text.md)).
- The host batches events of one type in each tick. One handler call can hold many events. Events apply in the order that they were raised.
- Decide calls run in parallel across plugins. One plugin copy handles its calls one at a time.

## Rules that the event pipeline milestone made precise

- **Modify** computes `clamp((base + sum of adds) * product of multiplies)` in `f64` and truncates toward zero. The result saturates to the range of the field. Clamps from many plugins intersect; an empty intersection takes the first clamp by the sort key, and the inspector notes it ([ADR-0038](../adr/ADR-0038-modify-arithmetic.md)).
- **Override and Set** use the sort key: higher band first, then rank, then plugin ID. Two Overrides with the same value agree and are not a conflict.
- **A timeout** gives the result that the field sets. A closed field counts as a Cancel in the plugin's band. The login `cancel` field is closed: a broken login check refuses logins instead of letting everyone in ([ADR-0044](../adr/ADR-0044-the-login-and-join-events.md)).
- **Apply** drops a decision whose check fails against live state and tries the next decision. If no decision is left the event is refused and nobody reacts.
- **Allow** works only in the admin band. An admin Cancel stands against an admin Allow.
- **Plugin events**: a plugin can define an event in its manifest and run an apply hook for it. Other plugins subscribe like to a host event.
- **Inspector**: [ADR-0042](../adr/ADR-0042-the-inspector-format.md).
