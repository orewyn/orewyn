# Blocks with behaviour

Preview: this API changes before 0.7.3.

A plugin can claim vanilla blocks and decide what they do. It claims pairs of a block and a hook, so that two plugins can hold different hooks of one block. The hooks are listed below ([ADR i1532](../../adr/i1532-plugins-give-blocks-their-behaviour.md)).

## Claim

```toml
[[plugin]]
id = "acme:crops"
version = "0.1.0"
kind = "extension"

[plugin.permissions]
request = ["host:blocks/behaviour", "host:blocks/read", "host:log/write"]

[plugin.blocks]
"minecraft:wheat" = ["random-tick"]
```

A pair that a plugin claims has only the plugin's rule, so wheat above grows only as the plugin says. A pair that no plugin claims keeps the rule of the core. Two plugins that claim the same pair stop the start with a message that names both. The plugin runs once for the instance: a claim does not go with a `scope` of world or region. Its claims hold in the worlds where it is enabled, which for an extension with no `worlds` list is the default world.

`host:log/write` is needed by every plugin with a claim, because its log lines leave the call that way.

## Build

Use the `block-plugin` feature, which is the `world-plugin` world with the blocks:

```toml
orewyn = { package = "orewyn-sdk", version = "0.0.1", default-features = false, features = ["block-plugin"] }
```

## Random ticks

The host picks the random ticks as vanilla does, `random_tick_speed` positions in each chunk section within the simulation distance, and keeps those on a claimed block. It gives the plugin the ticks of each world in one call for each tick. The SDK runs your handler once for each of them, in the order of the picks:

```rust,ignore
use orewyn::blocks::Level;
use orewyn::prelude::*;

#[orewyn::handlers(id = "acme:crops")]
impl Crops {
    #[orewyn::random_tick]
    fn grow(&mut self, _ctx: &mut Ctx, level: &mut Level<'_>, at: BlockPos) {
        if level.get(at) == Some(self.seedling) {
            let _ = level.set(at, self.ripe);
        }
    }
}
```

A block can have changed since it was picked, so read it before acting.

- `level.get(at)` answers from a copy of the chunk section of the block. The first read of a section in a call asks the host whether the copy is current and copies it only if it is not; later reads cost no call. `None` means that no chunk is loaded there.
- `level.set(at, state)` sets the block at once, as vanilla's `setBlock` does: the neighbours and the shapes around it react by the rules of the core, and clients see it at the end of the tick. A call sets at most 32,768 blocks. It raises no block event, so a plugin that watches `orewyn:block/grow` does not see it.
- `level.random(at)` gives random numbers for one block: the same for the same block in the same tick.
- `ctx.info` and the other log calls work. `ctx.raise` does not: raise an event in a later tick.

Block states exist once the worlds do, not when the plugin starts: ask `ctx.block_state` in the first call that needs a state.

A call that runs past its deadline traps as any call does, and what it set stays. Nothing is resent: the picks of that tick are lost.

## The other hooks

| Claim in `[plugin.blocks]` | Attribute | Arguments after `at` |
|---|---|---|
| `scheduled-tick` | `#[orewyn::scheduled_tick]` | |
| `neighbour-change` | `#[orewyn::neighbour_changed]` | |
| `shape` | `#[orewyn::shape_changed]` | |
| `placing` | `#[orewyn::placed]` | `old: BlockState` |
| `removing` | `#[orewyn::removed]` | `old: BlockState` |
| `use` | `#[orewyn::use_block]`, returns `true` to take the use | `player: PlayerHandle, face: u8, item: &str` |
| `block-event` | `#[orewyn::block_event]` | `id: u8, param: u8` |
| `entity-contact` | `#[orewyn::entity_inside]` | |

Beside `get` and `set`, a hook has `level.schedule(at, delay, priority)`, `level.event(at, id, param)` for a block event, `level.effect(at, event, data)` for a vanilla level event such as the particles of bone meal, and `level.destroy(at)`, which breaks a block and drops its loot.

## Cost

The cost of 10,000 crops against the native rules is in [performance](../../design/performance.md#crops-that-a-plugin-grows).
