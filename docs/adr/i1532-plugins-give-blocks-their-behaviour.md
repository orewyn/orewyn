# i1532. Plugins give blocks their behaviour in two ways

Status: accepted

## Context

Growth, fire, copper and redstone leave the core ([core](../design/core.md)), so a plugin has to run rules inside random ticks, scheduled ticks and block updates. [ADR 0208](0208-the-block-behaviour-contract.md) left that to native code, because one call for each neighbour update is too slow. A plugin also cannot be entered while it is in a call, and in vanilla a block that is set runs its own hooks before the set returns.

Two throwaway prototypes ran the unchanged redstone engine as a WebAssembly component on an in-memory world. Microseconds for a tick, medians:

| Circuit | Native | In the plugin, blocks read by section | In the plugin, a host call for each read | Host runs the chain, a call for each hook |
|---|---|---|---|---|
| 100 repeater clocks | 4,296 | 8,559 | 17,291 | 15,435 |
| Lever, 15 dust, lamp | 38 | 83 | 190 | 166 |
| 2 by 2 piston door | 3.2 | 9.3 | 15.0 | 12.8 |

- With the chain in the plugin, all 53 recorded cases pass and every write comes in the same order as natively, also in 150 random circuits. `lectern_pages` is left out, as in the native test.
- With a call for each hook, 50 cases pass, because the hooks of a set block run too late. Several copies of the plugin mend that, but split its state.
- 10,000 crops that are due at once take 2.1 ms in one call, 3.8 ms in a call each and 7.1 ms with a host call for each read; native code takes 1.2 ms. At the usual rate of random ticks the three are close.

## Decision

- **A plugin claims pairs of a block and a hook**, not whole blocks: random tick, scheduled tick, neighbour change, shape, placing, removing, use, block event and entity contact. One plugin holds a pair. Two that claim the same pair stop the start with a message. A pair that nobody claims keeps the rule of the core, or has none.
- **Random ticks are batched.** The host picks the ticks, keeps those whose state is claimed, and gives a world's ticks to the plugin in one call. The changes apply in the order of the ticks.
- **Chains run in the plugin.** The host calls it with a list of starts (due scheduled ticks, block events, neighbour changes). The plugin keeps the queue of updates and runs it to the end, depth first as vanilla does. Setting a block, scheduling a tick and an effect are host calls that apply at once and never call the plugin back.
- **Blocks are read by section.** The plugin holds a copy of the sections it reads, and writes go to the copy and the host. Each call begins with the list of sections that others changed since the last one. The SDK does this, so an author sees only `get` and `set`.
- **What a chain does to a block of the core runs at once**, natively, inside the host call. If that touches a pair of the plugin, the host call returns those updates and the plugin puts them in its running queue. A set that is made outside an update drains its queue before it returns.
- **What a chain does to a pair of another plugin runs after the call returns**, in order. This differs from vanilla: with a lamp in another plugin one recorded case fails. So all pairs that react to a signal belong to one plugin. For fallow that is `fallow:redstone`, with the neighbour change of lamps, copper bulbs, doors, trapdoors, gates, TNT, bells and note blocks, while the core keeps opening a door by hand and its shape.
- **A long tick is cut between starts, never inside a chain.** The host gives as many starts as fit the soft deadline and calls again in the same tick. One call for each start costs about 4 % more than one for all. One chain that passes the hard deadline is a trap, as for any call.

## Alternatives

- **Only batches, with the blocks around each tick passed in.** Enough for growth. A circuit needs many rounds in a tick, and each reads 45 to 290 blocks for each one that it writes.
- **The host runs the chain and calls for each hook.** Slower, and it breaks the order as said above.
- **Native code only.** Twice as fast for circuits, but then growth and redstone never leave the core.

## Consequences

- #1533 builds the contract, and a test plugin proves both ways.
- Circuits take about 2 to 3 times the native time in a plugin. Native redstone stays until the plugin passes the recordings (#1538), and the cost of a chain is a target for performance work.
- The prototypes had no light, no clients, no containers and only one real plugin, and they did not test the claim by hook or the cut between starts. #1533 measures the contract on the real kernel and tests both.
