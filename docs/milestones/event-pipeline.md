# Milestone: event pipeline

This is the prompt for the event pipeline milestone. It follows the roadmap entry "Event pipeline: decide, resolve, apply, react. Merge rules. Conflict reports at load." The name comes from mycelium, the network in the soil that carries signals between roots: the event pipeline carries what happened between plugins.

---

You are a senior Rust engineer. You build the event pipeline milestone of orewyn, on top of the world plugins milestone. Read `AGENTS.md`, `docs/design/` (above all [events](../design/events.md)) and the earlier milestone prompts first. Their rules, checks and principles still apply. This prompt adds to them and does not repeat them.

Goal: plugins decide on events together, and the result never depends on the order of the handlers. Each event moves through fixed states. The host merges decisions with the merge rule of each field, applies the result once against live state, then lets handlers react. Two plugins that could fight over a field are found when the instance starts, not while players play. An admin can see why each decision won or lost.

Project context:

- The instance plugins milestone built the minimal event path: one event (`orewyn:status/ping`), Set decisions only, a load error when two plugins set the same field, decisions applied in plugin-ID order. This milestone replaces that path with the full pipeline. The tests of the instance plugins milestone stay green unless this prompt changes their expected result.
- The world plugins milestone added world scope and two react-only world events (player enters world, player leaves world). Each copy receives the events of its world only. This milestone moves those events onto the pipeline unchanged: they have no fields to decide, so they use only Raised, Reacting and Done.
- Plugins are still called one after another. Parallel Decide calls come with region scope and parallel ticks in the parallel regions milestone. This milestone must give the same result as a parallel run: the property tests below prove it.
- Hot reload comes with the hot reload milestone. Conflict reports run at start only in this milestone; the hot reload milestone runs them again at each reload.

## Scope

In scope:

- The event state machine: Raised, Deciding, Resolved, Applying, Reacting, Done, with the limits of each state.
- All decision kinds: Allow, Cancel, Override, Set, Modify.
- Bands (admin, protection, gameplay, cosmetic), band moves in the config, and the admin rank.
- All merge rules: Veto, Value, Set operations, Pipeline. Named stages.
- The timeout result of each field: fail open or fail closed.
- Re-checks of decisions against live state at Applying.
- Child events, depth-first, with a depth limit. Events raised in Reacting.
- Batching: one handler call for all events of one type in a tick.
- Plugin-defined events: a plugin defines an event, its fields and its apply hook.
- Conflict reports at load.
- The event inspector.
- Two new host events, `orewyn:player/login` and `orewyn:player/join`, and the upgrade of `orewyn:status/ping` (see below).

Out of scope:

- Parallel Decide calls and parallel ticks (the parallel regions milestone). `ponytail:` comment on the sequential loop.
- Conflict checks at reload (the hot reload milestone).
- Replay (the benchmark tool milestone). The benchmark tool milestone records the kernel's inputs; the inspector file is versioned so that a replay can be compared with the original run decision by decision.
- Chat, commands, block, entity and combat events. They come with their milestones. The damage stages of the design are an example only.
- A live inspector UI or console command (the operations milestone). This milestone writes a file.
- Login checks that need cluster services, for example a ban list shared across instances (the cluster services milestone).

## Event model

An event type is defined by one contract. The contract sets, for each field: its type, its merge rule, the decision kinds it accepts, its timeout result and, for a staged calculation, its stage order.

Where the definition lives: WIT has no annotations for merge rules, so each event package has a sidecar file next to its WIT, `wit/<namespace>/<package>/events.toml`. The contract generator reads both. It checks that every field has a merge rule and a timeout result, and it generates the decision types, the Rust event types and the guest bindings. This adds to the contract schema approach of the instance plugins milestone. The owner approved it (decision 1 below).

```toml
[event."orewyn:status/ping"]
world = false            # no world handle: instance-scope copies only

[event."orewyn:status/ping".field.motd]
type    = "text"
merge   = "value"
kinds   = ["override", "set"]
timeout = "open"
```

Rules:

- An event with no world handle reaches only instance-scope copies. A world-scope plugin that subscribes to it is refused at load with a reason. This follows the design rule for contract calls with no routable handle.
- Decision types are typed per field. A Modify decision on a text field, or an Allow on a value field, cannot be built in the guest bindings. The host also refuses such a decision in the manifest at load.

## State machine

Each event is a value that moves through typed states, as connections do ([ADR-0006](../adr/ADR-0006-typestate-connection.md)). An illegal transition does not compile.

| State | What happens | What handlers can do |
|---|---|---|
| Raised | The edge, the kernel or a plugin raises the event. It joins the batch of its type for this tick. | Nothing |
| Deciding | Each subscribed copy gets the batch and the same read-only snapshot. | Read only. Return decisions. |
| Resolved | The host merges the decisions. A cancelled event goes straight to Done. | Nothing |
| Applying | The host re-checks each winning decision against live state, then applies the result once. Apply can raise child events. | Nothing |
| Reacting | Each copy that subscribed to react sees the result. | Side effects: write components, call contracts, raise events, log. Cannot change the result. |
| Done | The record is complete. | Nothing |

Limits:

- Deciding is read-only. In a decide call, host imports that write state, raise events or call a contract return an error. The decide export returns decisions and nothing else.
- Contract calls in Decide: the test plugin of the instance plugins milestone calls `test:greeter/api` from its status handler. That is a side effect channel. A contract function marked `read-only` in the sidecar file may be called in Decide, and no other (decision 2 below). Mark `test:greeter/api` read-only so the test of the instance plugins milestone stays green.
- Reacting cannot change the result: the react export returns a command buffer, which has no decision type.

Ordering:

- Events of one type in one tick go to each copy in one call, in the order they were raised. They apply in that order.
- Apply can raise a child event. The child runs all its states before its parent continues (depth-first, as vanilla does).
- A chain of child events has a depth limit, `events.max-child-depth`, default 16. Over the limit, the host cancels the child and logs it with the chain of parents. The parent continues.
- An event raised in Reacting runs after the current chain completes, in the same tick. Each pass of such events is one generation. After `events.max-child-depth` generations in one tick, the rest move to the next tick and the host logs it. This keeps a react loop from stalling the tick (decision 3 below).

## Decisions and merge rules

Kinds, by precedence: Allow (1, admin band only), Cancel (2), Override (3), Set (4), Modify (5). Bands, high to low: admin, protection, gameplay, cosmetic. Bands break ties in the same kind. Bands never change the precedence of kinds.

| Merge rule | Result |
|---|---|
| Veto | Allow removes Cancels from lower bands. Any Cancel left cancels the event. A Cancel in the admin band stands against an admin Allow. |
| Value | The winning Override is the final value. Otherwise the winning Set (or the default) is the base, then all Modifies apply: the sum of adds, then the product of multipliers, then the clamp. Ties in one kind: band, then admin rank. |
| Set operations | Start from the default collection. Apply all adds and removes. Remove wins over add. |
| Pipeline | Each transform runs in turn on the output of the one before, by band, then admin rank, then plugin ID. |

Rules:

- The host sorts decisions by (kind precedence, band, admin rank, plugin ID) before it merges. Thus the result does not depend on call order. Multipliers apply in that order too, because float multiplication is not associative.
- Two decisions of the same kind with the same value are not a conflict. The inspector shows both as agreeing.
- Modifies from all plugins combine. Clamps combine as the intersection of their ranges. An empty intersection takes the clamp of the first decision in the sort order, and the inspector says so.
- Integer fields: the host computes Modify in `f64` with `libm`, then rounds toward zero and saturates to the field type. Document it in the event reference.
- Set operations keep the default order, then the adds in sort order. Duplicates collapse to the first.
- A staged calculation is a list of fields. Each stage's result is the input of the next. Each stage has its own decisions.
- Timeout result: when a decide call hits the hard deadline or traps, each field it declared takes the field's timeout result. Fail closed counts as a Cancel in the plugin's band. Fail open counts as no decision. A soft-deadline overrun only goes into the inspector.

Re-check at Applying:

- Each field can name an apply check in its sidecar entry. The host runs it against live state, in raise order. A decision that fails its check is dropped, and the field falls back to the next decision in the sort order.
- Every handle in a decision is checked again. A handle to an entity that left between Raised and Applying fails its decision.

## Bands, ranks and conflict reports

Manifest (adds to the `[events]` table of the instance plugins milestone):

```toml
band = "protection"

[events."orewyn:player/login".decide]
cancel = ["cancel"]
reason = ["set"]

[events."orewyn:player/join"]
react = true
```

Config:

```toml
[plugins."example:motd"]
band = "cosmetic"              # moves the plugin; the manifest band is the default

[events]
max-child-depth = 16
rank = ["example:status", "example:motd"]   # breaks ties in one band, first wins

[events.inspector]
enabled = false
path = "logs/events.jsonl"
max-mib = 64
```

`ponytail:` one global rank list. Upgrade path: a rank list for each event field, if admins need different winners on different fields.

Conflict report at load:

- After the dependency graph resolves, the host collects, for each event field, every enabled copy that declares Override or Set on it, with its band after config moves.
- Two or more plugins in one band, on one field, with the same kind, and not all in `events.rank`: a conflict.
- The host reports every conflict at once, not only the first, and then refuses to start. Each entry names the event, the field, the kind, the band, the plugins, and the two fixes: add them to `events.rank`, or move one to another band.
- An Allow declared by a plugin outside the admin band is an error in the same report.
- Pipeline fields in one band with no rank are not a conflict, because plugin ID gives a defined order. The report lists them as warnings.
- `orewyn --check-plugins` prints the report and exits with status 0 when there are no errors, without binding the port. An admin can then fix a config before a restart.

The rule of the instance plugins milestone that "two plugins that set the same field fail the load" becomes the same-band case of this rule.

## Event inspector

- The host records each state change of each event: tick, event ID, parent ID, type, state, and the world for world-scope events.
- For each decision: plugin, copy, band, kind, field, value, and the outcome: won, agreed, lost (lower kind, lower band, lower rank, removed), dropped at apply (with the check that failed), timed out, or overran the soft deadline.
- Records go into a bounded in-memory buffer. With `events.inspector.enabled`, a background writer appends them to `path` as JSON lines. When the buffer is full, the host drops the oldest records and counts the drops in the file. The tick never waits on the writer.
- The JSON line format is documented in `docs/reference/` and has a version field, so that the benchmark tool milestone can compare a replay with the original run.

## Host events

`orewyn:status/ping` (from the instance plugins milestone):

| Field | Merge rule | Kinds | Timeout |
|---|---|---|---|
| `motd` | Value | Override, Set | open |
| `version-name` | Value | Override, Set | open |
| `protocol` | Value | Override, Set | open |
| `online` | Value | Override, Set, Modify | open |
| `max` | Value | Override, Set, Modify | open |
| `sample` | Set operations | Add, Remove | open |
| `favicon` | Value | Override, Set | open |

The change from the instance plugins milestone: `sample` becomes Set operations, as the design says for collections, and the counts accept Modify. This change is decided (decision 5 below).

`orewyn:player/login` (new). The edge raises it after the session check and before login success. It carries the player profile, the remote address and the address the client typed.

| Field | Merge rule | Kinds | Timeout |
|---|---|---|---|
| `cancel` | Veto | Allow, Cancel | closed |
| `reason` | Value | Override, Set | open |

- A cancelled login sends a login disconnect with the resolved reason, or a default reason.
- Apply re-checks the player limit. With one free slot and two logins in one batch, the first in raise order joins; the second is disconnected because the instance is full.
- Plugins cannot change authentication. This event adds checks only.

`orewyn:player/join` (new). The edge raises it when the player enters play. It routes to the copy of the player's world.

| Field | Merge rule | Kinds | Timeout |
|---|---|---|---|
| `tab-header` | Pipeline | Transform | open |
| `tab-footer` | Pipeline | Transform | open |

- The edge sends the resolved header and footer in the tab list packet.
- Join has no Cancel. A plugin that wants to refuse a player uses the login event.

Plugin-defined events:

- A plugin defines an event in its own namespace, with WIT and a sidecar file, as host events are defined. Its manifest lists it under `[events.defines]`.
- The defining plugin exports the apply hook. The hook gets the resolved result and live component reads, and returns a command buffer: component writes and child events. Its checks drop decisions as host checks do.
- No subscriber means no effect, as the design says.

## Crates and layout

No new crates. This keeps the layout of the instance plugins milestone. Ask before you add one.

- `orewyn-kernel`: the pipeline, in a nested `events/` module: `state`, `decision`, `merge/` (one file for each rule), `apply`, `chain`, `inspector`. The merge code is pure, so most unit and property tests need no Wasmtime.
- `orewyn-plugin`: bands, ranks and the conflict report, because they need only manifests and config.
- `orewyn-contracts` and `xtask`: the sidecar format and the generated decision types.
- `orewyn-edge`: raises the login and join events and maps their neutral results to packets.
- `orewyn-config`: the new keys.

Deterministic checks (add to `cargo xtask check`, not to `AGENTS.md` text):

- Every event field in every sidecar file has a merge rule, a list of kinds that the rule accepts, and a timeout result.
- Allow appears only on Veto fields; Modify only on numeric Value fields; Transform only on Pipeline fields.
- `docs/reference/events.md`, generated from the sidecar files, is up to date.
- The kernel's `events` module uses no `HashMap` or `HashSet` (clippy `disallowed-types` for that module, with a reason).

## Testing

Integration tests assert what a client or an admin can observe: the server list, a login refusal and its reason, the tab list, a start that fails with a report, and the inspector file.

Integration tests:

- No plugins: behaviour is as in the protocol and status milestone. All tests of the instance plugins and world plugins milestones pass, except the field-conflict test, which now expects the conflict report.
- Bands: a protection plugin and a gameplay plugin set `motd`. The client sees the protection value. The inspector shows the other as lost to a higher band. Move the gameplay plugin to admin in the config: the client sees its value.
- Kinds over bands: a cosmetic Override beats an admin Set on `max`.
- Modify: base `max` 20, one plugin adds 5, another multiplies by 2: the client sees 50. Add a clamp to 40: 40. Add a Set of 10: 30. Add an Override of 7: 7.
- Same value: two ranked plugins Override `motd` with the same text. The inspector shows them as agreeing.
- Conflict report: three same-band plugins set `motd` and two set `max`. The start fails; the report names both fields, all plugins, and both fixes. With `events.rank`, the start succeeds and the first ranked plugin wins. `--check-plugins` prints the same report without starting.
- Allow outside admin: the start fails with a report entry.
- Login veto: a protection plugin cancels one name. That client gets the plugin's reason; another client joins. An admin-band plugin Allows the name: the client joins.
- Login fail closed: a login check that loops forever. The client is refused with a timeout reason within one tick plus the hard deadline. The status ping in the same tick fails open and shows defaults for that plugin's fields.
- Apply re-check: max players is the online count plus one. Two clients log in in one tick. One joins; the other is refused as full.
- Set operations: plugin A adds "Alice" and "Bob" to `sample`; a lower-band plugin B removes "Bob". The client sees only "Alice".
- Pipeline: two plugins transform `tab-header` (one adds a prefix, one makes the text gold). The client sees the composition in band order. Rank them the other way in one band: the client sees the other composition.
- Child events: a test plugin defines `test:chain/step`, whose apply raises a child until a counter ends. The inspector shows the depth-first order. At depth 17, the child is cancelled, the log names the chain, and the parent completes. With `max-child-depth = 4`, the cut moves to depth 5.
- Apply drop: a test plugin defines `test:shop/take` with a stock component of 1. Two takes in one batch: the first wins; the second is dropped at apply with the check named in the inspector. A status plugin shows the stock as 0.
- React: a react handler on join writes a join counter component; a status plugin shows the count in the MOTD.
- React generations: a react handler raises an event whose react raises another, without end. The tick still completes on time; the log shows the deferral.
- Read-only Decide: a decide handler that writes a component or raises an event gets an error. The client does not see the effect.
- Batching: ten pings in one tick reach a counting test plugin in one call.
- Order independence: the same plugins with their packages renamed (so they load in another order) give the same status response and the same inspector decisions.
- World routing: two worlds with one copy each; a join in world A reaches only A's copy. A world-scope plugin that subscribes to `orewyn:status/ping` is refused at load.
- A trap or a slow plugin in any phase never disconnects a joined player.

Property tests:

- For each merge rule, any permutation of the decisions gives the same result.
- Kind precedence: adding a decision of a lower kind never changes a result that a higher kind set.
- Bands: in one kind, the highest band wins, whatever the order.
- Remove wins: an element that any decision removes is never in the result.
- Modify: the result equals clamp((base + sum of adds) × product of multipliers), for generated values.
- State machine: for random sequences of raises, cancels, child raises and react raises, the recorded states of each event form a path in the allowed graph, and each child completes before its parent continues.
- Conflict report: the set of conflicts does not depend on the order of plugins or config keys.

Fuzz tests:

- Sidecar `events.toml` parsing and the `[events]` manifest table. No panic.
- Decision lists from a guest: random decision values for each field type never panic the host.

Benchmarks (record the numbers; there is no target yet):

- Cost of one event against the number of subscribed handlers (1, 10, 100). The curve must be linear.
- Resolve cost against the number of decisions on one field (1, 100, 10,000).
- Batching: 1,000 events in one call against 1,000 calls of one event.
- Inspector overhead, on and off.

Manual check: a real vanilla client is refused by a ban test plugin with its reason, and sees a header in the tab list built by two plugins.

## Docs and decisions

- Update `docs/design/events.md`: remove the note that the pipeline below is not built yet and record each rule this prompt makes precise (clamp intersection, integer rounding, react generations, read-only contract calls).
- A guide in `docs/guides/events.md`: bands, ranks, reading a conflict report, the inspector file.
- `docs/reference/events.md` and the new config keys through `cargo xtask docs`.
- An ADR for each decision. At least: the sidecar event file, typestate events, the sort key for merges, Modify arithmetic, the global rank list, react generations, read-only calls in Decide, the inspector format, the `--check-plugins` flag, the login and join events, the `sample` merge rule.

## Acceptance criteria

This milestone is done when all of these are true:

- [ ] `cargo xtask check` passes, with the new deterministic checks.
- [ ] With no plugins, behaviour is as in the protocol and status milestone. The tests of the instance plugins and world plugins milestones pass, except as stated here.
- [ ] Each event moves through the six states. Decide is read-only; React cannot change the result.
- [ ] All five decision kinds, four bands and four merge rules behave as specified. The result does not depend on handler order; the property tests prove it.
- [ ] Each field's timeout result applies on a timeout or a trap.
- [ ] Apply re-checks decisions against live state and drops those that fail.
- [ ] Child events run depth-first with the depth limit. Events from React run after the chain in the same tick, within the generation limit.
- [ ] Plugins can define events and their apply hooks.
- [ ] The conflict report lists every same-band conflict at start, and `--check-plugins` prints it.
- [ ] The inspector file shows each state, each decision and why it won or lost.
- [ ] The login and join events work in a real vanilla client.
- [ ] Docs, guides, reference and ADRs are updated as listed.
- [ ] Benchmark numbers are recorded in the report.

## How to work and report

Work in this order. Make each step work end to end before the next. Push each step to `main` as conventional commits; each commit passes `cargo xtask check`.

1. ADRs for the sidecar file, the merge sort key and each decision below.
2. Pure merge rules and decision types in `orewyn-kernel`, with the property tests.
3. The typestate event and the state machine. Port `orewyn:status/ping` onto it; the tests of the instance plugins milestone stay green.
4. Sidecar format, generator output, the deterministic checks and `docs/reference/events.md`.
5. Bands, config moves, rank and the conflict report, with `--check-plugins`.
6. Timeouts, apply re-checks, child events, React and generations.
7. Plugin-defined events and their apply hooks.
8. The login and join events in the edge.
9. The inspector.
10. The rest of the tests, fuzz targets, benchmarks, docs.

Ask before you change the scope, the acceptance criteria, the crate layout or the host event fields. If ponytail challenges a requirement, record the challenge in the report and keep the requirement.

At the end, report: what works with test results; each acceptance criterion done or not; each change from this prompt with its reason; problems, failed approaches and open questions; the benchmark numbers.

## Decisions

These were open questions in the first draft of this prompt. The owner approved decision 1 and delegated the rest; each takes the recommended option. Record each one in an ADR.

1. Merge rules live in a TOML sidecar file next to each WIT package, as the packet schema uses TOML. Rejected: tags in WIT doc comments, one WIT record type per merge rule.
2. In Decide, a plugin can call only contract functions marked `read-only` in the sidecar file. Rejected: no contract calls in Decide; all calls with no guarantee.
3. Events raised in React run in the same tick for at most `max-child-depth` generations, then defer to the next tick with a log line. Rejected: cancelling them.
4. One global `events.rank` list. `ponytail:` upgrade path to a list for each event field.
5. `sample` uses Set operations, and `online` and `max` accept Modify, as the design says for collections and numbers.
6. The login veto is fail closed. A slow or broken login check refuses logins until the admin disables it; the refusal reason says so.
7. An admin Cancel stands against an admin Allow, because Allow removes only Cancels from lower bands.
8. Pipeline fields in one band with no rank run in plugin-ID order, with a warning in the conflict report. Rejected: a load error.
