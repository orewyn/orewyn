# ADR-0561. Plugins claim block hooks, and chains run in the plugin

## Context

Growth, fire, copper and redstone leave the core. A plugin cannot be entered while it is in a call, one call for each neighbour update is too slow, and in vanilla a block that is set runs its own hooks before the set returns. A host that runs the chain and calls for each hook breaks that order, and native code only would keep growth and redstone in the core.

## Decision

- A plugin claims pairs of a block and a hook, not whole blocks: random tick, scheduled tick, neighbour change, shape, placing, removing, use, block event and entity contact. One plugin holds a pair. Two that claim the same pair stop the start with a message. A pair that nobody claims keeps the rule of the core, or has none.
- Random ticks are batched: the host picks the ticks, keeps those whose state is claimed, and gives a world's ticks to the plugin in one call. The changes apply in the order of the ticks.
- Chains run in the plugin. The host calls it with a list of starts (due scheduled ticks, block events, neighbour changes). The plugin keeps the queue of updates and runs it to the end, depth first as vanilla does. Setting a block, scheduling a tick and an effect are host calls that apply at once and never call the plugin back.
- Blocks are read by section. The plugin holds a copy of the sections it reads, and writes go to the copy and the host. The SDK does this ([ADR-0562](ADR-0562-the-sdk-checks-each-section-by-its-version.md)), so an author sees only `get` and `set`.
- What a chain does to a block of the core runs at once, natively, inside the host call. If that touches a pair of the plugin, the host call returns those updates and the plugin puts them in its running queue. A set that is made outside an update drains its queue before it returns.
- What a chain does to a pair of another plugin runs after the call returns, in order. This differs from vanilla, so all pairs that react to a signal belong to one plugin. For fallow that is `fallow:redstone`, with the neighbour change of lamps, copper bulbs, doors, trapdoors, gates, TNT, bells and note blocks, while the core keeps opening a door by hand and its shape.
- A long tick is cut between starts, never inside a chain. The host gives as many starts as fit the soft deadline and calls again in the same tick. One chain that passes the hard deadline is a trap, as for any call.

## Consequences

- Circuits take about 2 to 3 times the native time in a plugin. Native redstone stays until a plugin passes the recordings.
