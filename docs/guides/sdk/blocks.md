# Blocks with behaviour

Preview: this API can still change.

A plugin can claim vanilla blocks and decide what they do. It claims pairs of a block and a hook, so that two plugins can hold different hooks of one block. The hooks are listed below ([ADR-0561](../../adr/ADR-0561-plugins-give-blocks-their-behaviour.md)).

## Claim

```toml
[[plugin]]
id = "acme:crops"
version = "0.1.0"

[plugin.permissions]
request = ["host:blocks/behaviour", "host:blocks/read", "host:log/write"]

[plugin.blocks]
"minecraft:wheat" = ["random-tick"]
```

A pair that a plugin claims has only the plugin's rule, so wheat above grows only as the plugin says. A pair that no plugin claims keeps the rule of the core. Two plugins that claim the same pair stop the start with a message that names both. A claim holds in every world.

`host:log/write` is needed by every plugin with a claim, because its log lines leave the call that way.

## Build

Use the `block-plugin` feature, which is the `world-plugin` world with the blocks:

```toml
orewyn = { package = "orewyn-sdk", version = "0.0.1", default-features = false, features = ["block-plugin"] }
```

## Random ticks

The host picks the random ticks as vanilla does, `random_tick_speed` positions in each chunk section within the simulation distance, and keeps those on a claimed block. It gives the plugin the ticks of each world in calls of at most 256, all in the same tick. The SDK runs your handler once for each of them, in the order of the picks:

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
- `level.set(at, state)` sets the block at once, as vanilla's `setBlock` does: the neighbours and the shapes around it react by the rules of the core, and clients see it at the end of the tick. A call sets at most 32,768 blocks. It raises no block event, so a plugin that watches `orewyn:block/grow` does not see it: for a change that others may watch and cancel, use [`level.change`](#changes-that-other-plugins-can-cancel).
- `level.random(at)` gives random numbers for one block: the same for the same block in the same tick.
- `ctx.info` and the other log calls work. `ctx.raise` does not: raise an event in a later tick.

Block states exist once the worlds do, not when the plugin starts: ask `ctx.block_state` in the first call that needs a state.

A call that runs past its deadline traps as any call does, and what it set stays. Nothing is resent: the starts of that call are lost.

## Weather ticks

A plugin can decide what rain, snow and cold leave on blocks: ice, snow layers, filled cauldrons ([ADR-3980](../../adr/ADR-3980-plugins-do-what-the-weather-leaves-on-blocks.md)). The claim is for whole worlds, not for a block, because snow falls on any block:

```toml
[[plugin]]
id = "acme:winter"
version = "0.1.0"
weather-ticks = true

[plugin.permissions]
request = ["host:blocks/behaviour", "host:blocks/read", "host:blocks/write", "host:log/write"]
```

One plugin holds the claim, in every world. Two stop the start with a message that names both. The plugin needs the `block-plugin` feature.

The instance picks the columns as vanilla does: each chunk within the simulation distance gets one with one chance in 48, `random_tick_speed` times a tick. It gives the plugin those of each world in calls of at most 256, all in the same tick. The SDK runs your handler once for each column:

```rust,ignore
use orewyn::blocks::{Falls, Level};
use orewyn::prelude::*;

#[orewyn::handlers(id = "acme:winter")]
impl Winter {
    #[orewyn::weather_tick]
    fn weather(&mut self, _ctx: &mut Ctx, level: &mut Level<'_>, at: BlockPos, falls: Falls) {
        if falls == Falls::Snow && level.get(at) == Some(self.air) {
            let _ = level.set(at, self.snow);
        }
    }
}
```

- `at` is the first free block above everything that blocks motion or holds a fluid, so the ground or the water is the block below it.
- `falls` is `Rain`, `Snow` or `Nothing`. Columns come in dry weather too, because water freezes without rain. The temperature of a biome is in `host:registry/read.biome-climate`.
- The level reads and changes blocks as in every block hook. Use [`level.change`](#changes-that-other-plugins-can-cancel) for ice and snow, so that others can watch and cancel them.
- A claimed tick costs what the handler does. With 1,089 chunks simulated and `random_tick_speed` 3, a tick had 67 columns: picking them took 0.09 ms, and the call of a test plugin that reads and sets the block under each took 1.5 ms (median, release build, 4 cores). Without a claim nothing changes.
- While a plugin holds the claim, the instance forms no ice or snow and fills no cauldron, also when the plugin fails. Rain still puts out fire and wets farmland.

## Minecarts

A plugin can move the minecarts in place of the instance ([ADR-4072](../../adr/ADR-4072-a-plugin-moves-the-minecarts.md)). The claim is for every cart of every world:

```toml
[[plugin]]
id = "acme:rails"
version = "0.1.0"
minecarts = true

[plugin.permissions]
request = ["host:blocks/behaviour", "host:blocks/read", "host:blocks/write", "host:log/write"]
```

One plugin holds the claim. Two stop the start with a message that names both. The plugin needs the `block-plugin` feature.

Once in each tick, your handler gets the carts of one world that are in ticking chunks, at most 256 in a call. Change where each one is:

```rust,ignore
use orewyn::blocks::{Level, Minecart};
use orewyn::prelude::*;

#[orewyn::handlers(id = "acme:rails")]
impl Rails {
    #[orewyn::minecart_tick]
    fn ride(&mut self, _ctx: &mut Ctx, level: &mut Level<'_>, carts: &mut [Minecart]) {
        for cart in carts {
            let [x, y, z] = cart.position.into();
            let [vx, vy, vz] = cart.velocity.into();
            cart.position = [x + vx, y + vy, z + vz].into();
        }
    }
}
```

- The instance moves no cart: no gravity, no rails, no drag, no turning and no collision with blocks or carts. A cart that you leave as it is stays where it is, also when the call fails.
- `velocity` holds what pushes, hits, explosions and `push-cart` added since your last call. Players and carts that meet still push each other.
- The level reads and changes blocks as in every block hook, so you can read rails and power a detector rail. A cart that you move onto a block gives it the same contact as before.
- The instance keeps seats, the check of a rider's moves, saving and damage.
- The instance also keeps what the kinds do besides riding: the slots of chest and hopper carts, the fuel of a furnace cart, activator rails, the fuse of a TNT cart, and fire and lava. Set `collided` when something stopped the cart, so that a fast TNT cart explodes.
- `push` drives a furnace cart that has fuel. `facts.fill` says how full a chest or hopper cart is, and `facts.ridden` whether someone sits in it.
- Each part of `velocity` and `push` is cut to 10. The instance refuses the moves of a call if one is not finite or is beyond 30 million blocks.

## Hooks of your own blocks

The blocks of the core react to a change before it returns. The hooks of your own claimed blocks run after your running hook returns, unless you make the change in order. Vanilla runs them inside the change, and a circuit can depend on that.

Implement `orewyn::blocks::React` on what runs your hooks, and make one change in `level.in_order`:

```ignore
impl React for Circuit {
    fn react(&mut self, level: &mut Level<'_>, reaction: Reaction) {
        if let Reaction::ShapeChanged { at, side } = reaction {
            self.shaped(level, at, side);
        }
    }
}

level.in_order(self, |level| level.set(at, powered))?;
level.schedule(at, 2, 0)?; // after your other blocks have heard of the set
```

The reactions are the neighbour, shape, placing and removing hooks. A change made inside `react` can go through `in_order` too. Only the first change in the closure is held.

## Changes that other plugins can cancel

`level.change(cause, from, &[(at, state), ..])` changes blocks as the core's own rules do. The `Cause` names the event that it raises: `Grow`, `Spread`, `Burn`, `Ignite`, `Fade`, `Form` or `Decay` for `orewyn:block/grow` to `orewyn:block/decay` ([events](events.md)). The event carries `from`, the first block of the list as `to`, and its state.

```rust,ignore
#[orewyn::random_tick]
fn grow(&mut self, _ctx: &mut Ctx, level: &mut Level<'_>, at: BlockPos) {
    let _ = level.change(Cause::Grow, at, &[(at, self.ripe)]);
}
```

While no plugin watches the event, the blocks are set at once and the call returns `true`. While one does, it returns `false`: the blocks are set in the next tick, unless a plugin cancels the event or the first block changed in the meantime. `Burn` primes TNT that it burns, and `Decay` takes the blocks away with their drops, whatever state is given.

## The other hooks

A call holds at most 256 starts of one hook. When more wait, the host calls again in the same tick, and each call has its own deadlines. So do not count calls to count ticks, and keep what must be shared between starts in the plugin or in the world.

| Claim in `[plugin.blocks]` | Attribute | Arguments after `at` |
|---|---|---|
| `scheduled-tick` | `#[orewyn::scheduled_tick]` | |
| `neighbour-change` | `#[orewyn::neighbour_changed]` | `source: BlockState`, the default state of the block that caused the update; as in vanilla, a set with updates names the block that was there before, while `setblock` and `fill` name the block they put there (air when they clear one) unless their `destroy` mode broke the old one |
| `shape` | `#[orewyn::shape_changed]` | `side: Side`, the side of the claimed block where the neighbour changed |
| `placing` | `#[orewyn::placed]` | `old: BlockState` |
| `removing` | `#[orewyn::removed]` | `old: BlockState` |
| `use` | `#[orewyn::use_block]`, returns `Option<ItemCost>`: the cost takes the use ([using a block](#using-a-block)) | `used: BlockUse, item: &str` |
| `held-use` | `#[orewyn::hold_use]`, `#[orewyn::held_use]` and `#[orewyn::held_use_ended]` ([held use](#hold-an-item-on-a-block)) | |
| `block-event` | `#[orewyn::block_event]` | `id: u8, param: u8` |
| `bone-meal` | `#[orewyn::bone_meal]`, returns `true` to take the bone meal | |
| `grow-tree` | `#[orewyn::grow_tree]`, returns `true` if something grew | |
| `entity-contact` | `#[orewyn::entity_inside]` | |
| `moving-tick` | `#[orewyn::moving_tick]` | |
| `step-on` | `#[orewyn::stepped_on]` | `who: &HitTarget, sneaking: bool` |
| `fall-on` | `#[orewyn::fallen_on]` | `who: &HitTarget, fallen: f64` |
| `douse` | `#[orewyn::doused]` ([powder snow](#powder-snow-that-puts-a-fire-out)) | `who: &HitTarget, may_interact: bool` |
| `block-entity-tick` | `#[orewyn::block_entity_tick]` ([block entities](#block-entities)) | |
| `dispense` | `#[orewyn::dispensed]`, returns `Option<ItemCost>` ([dispensers](#dispensers)) | `facing: u8, item: &str` |
| `compost` | `#[orewyn::composted]`, returns `true` if the item went in ([composters](#composters)) | `item: &str` |
| `projectile-hit` | `#[orewyn::struck]`, returns `StrikeOutcome` ([projectiles](#projectiles)) | `strike: &Strike` |
| `lightning-strike` | `#[orewyn::lightning_struck]`, returns `true` to take the strike ([lightning](#lightning)) | |
| `build` | `#[orewyn::built]`, returns `true` to take the head ([mobs of blocks](#build-a-mob-from-blocks)) | `head: BlockState, player: Option<PlayerHandle>` |

The hooks `smelt`, `brew`, `enchant`, `smith`, `forge`, `grind`, `weave`, `chart`, `beacon` and `conduit` are the [station blocks](#station-blocks). `loot` is for [containers with a loot table](#containers-with-a-loot-table).

A block that claims `bone-meal` hears bone meal from every source: a hand that `use` did not take, a dispenser and `ctx.bone_meal` of any plugin. The core has no rule for bone meal: on a block that no plugin claims it does nothing and is kept. `true` uses up one bone meal of a hand or dispenser and shows the particles; `false` leaves the item and nothing happens. Only the main hand gives bone meal.

### Powder snow that puts a fire out

Claim `douse` of `minecraft:powder_snow` to hear which burning player, mob or arrow the snow put out, in the tick in which the fire goes out. The core puts out the fire and freezes the body, and leaves the snow where it is, with or without a claim: only a plugin melts it ([ADR-3681](../../adr/ADR-3681-plugins-melt-powder-snow.md)). Only powder snow puts anything out, so a `douse` claim of another block is never called.

`may_interact` says whether who was burning may change the block: a player by the protection of the world, a mob or an arrow while `mob_griefing` is on. The plugin keeps to it:

```rust,ignore
#[orewyn::doused]
fn melt(&mut self, _ctx: &mut Ctx, level: &mut Level<'_>, at: BlockPos, _who: &HitTarget, may_interact: bool) {
    if may_interact {
        let _ = level.set(at, self.air);
    }
}
```

A body that is in two blocks of powder snow is told once for each.

### Composters

A composter that claims `compost` hears of every item that a hopper, a dropper or a plugin puts into it, and loses the core's rule for them. That rule is for those alone: a click on a composter is `use` ([ADR-3422](../../adr/ADR-3422-plugins-say-what-goes-into-a-composter.md)). Return `true` if the item went in: it is then used up, and you set the block with `level`. Return `false` to leave it where it is. An item that a plugin wrote with `set_container` and that you refuse drops at the composter.

A hopper asks again in each tick while it holds an item that you refuse. A player's click is the `use` claim, so claim both.

### Projectiles

Orewyn does nothing to a block that a projectile hits, but for the signal of a target and the tilt of a big dripleaf. A block that claims `projectile-hit` decides what happens to it, and loses those two as well. The projectile goes on as after any hit ([ADR-3406](../../adr/ADR-3406-plugins-claim-projectile-hits.md)). `strike.may_interact` and `strike.breaks_blocks` hold the game rules; the plugin keeps to them.

Set blocks and play effects with `level`. Return what only the core can do:

| `StrikeOutcome` | The core |
|---|---|
| `Nothing` | does nothing more |
| `Prime` | lights the block as TNT that belongs to who shot |
| `Break` | breaks the block, with the loot of a block that the projectile broke |
| `Rang` | counts `bell_ring` for the player who shot |
| `Signal(1..=15)` | counts `target_hit` for the player who shot, with the advancements of that signal |

### Lightning

A block that claims `lightning-strike` hears that a bolt came down on it. The plugin can change the block and the blocks around it with `level`. Orewyn does not read what the hook returns. It lights fire and powers and sparks a lightning rod either way, and it cleans no copper ([ADR-3411](../../adr/ADR-3411-plugins-claim-lightning-strikes.md)).

```rust,ignore
#[orewyn::lightning_struck]
fn cleaned(&mut self, ctx: &mut Ctx, level: &mut Level<'_>, at: BlockPos) -> bool {
    let cleaned = ctx.block_state("minecraft:copper_block");
    if let Err(e) = cleaned.and_then(|s| level.set(at, s)) {
        ctx.warn(format!("could not clean: {e}"));
    }
    true
}
```

The event `orewyn:world/lightning-strike` comes before the bolt, a cancel of it leaves no bolt at all, and `set_harmless(true)` leaves a bolt that lights no fire and hurts nothing.

A block that claims `grow-tree` answers `ctx.grow_tree` of any plugin, and Orewyn grows no tree itself ([ADR-3159](../../adr/ADR-3159-grow-tree-is-a-hook-and-growth-answers.md)). Grow the tree yourself, and return `true` if something grew. The claim is apart from `bone-meal`, so claim both on a sapling that your plugin grows.

`used` is an `orewyn::blocks::BlockUse`: `player`, `face`, `cursor` (where on the block, from 0 to 1 on each axis) and `hand` (`Hand::Main` or `Hand::Off` of `orewyn::events`). `item` is what that hand holds. A use with the off hand reaches claimed blocks only, and only with an item in that hand: a client sends it after any main-hand use that it expects to do nothing.

Beside `get` and `set`, a hook has `level.schedule(at, delay, priority)`, `level.event(at, id, param)` for a block event, `level.effect(at, event, data)` for a vanilla level event such as the particles of bone meal, and `level.destroy(at)`, which breaks a block and drops its loot and what it held. Outside a block hook, `ctx.play_level_event(world, at, event, data)` plays a level event ([what a plugin causes](data.md#causing-what-vanilla-causes)).

A client that uses an item on a block often shows and plays what the use does by itself. `ctx.play_level_event_except(world, at, event, data, player)` and `ctx.play_sound_at_except(world, &sound, at, player)` leave that player out, in a block hook too. Players who do not see them get neither, as for what the instance plays itself.

A block that makes a sound plays it with `ctx.play_sound_at`, which every player near hears: closer than 16 blocks, or 16 times a volume above 1. It needs `host:display/write`, and a plugin plays at most 256 sounds a tick this way.

```rust
use orewyn::blocks::Level;
use orewyn::prelude::*;

fn extend_sound(ctx: &mut Ctx, level: &Level<'_>, at: BlockPos) -> Result<(), Error> {
    let sound = Sound::new("block.piston.extend").category(SoundCategory::Block);
    let centre = [at.x, at.y, at.z].map(|v| f64::from(v) + 0.5);
    ctx.play_sound_at(level.world(), &sound, centre)
}
```

## Using a block

`#[orewyn::use_block]` returns `None` to let the click go on as for any block, or what the click costs the held item to take it ([ADR-3421](../../adr/ADR-3421-a-claimed-use-answers-with-its-cost.md)). The costs are those of [`ItemCost`](#dispensers); `ItemCost::Keep` takes the click for free.

The server takes the cost from the hand that clicked, so your plugin does not write the inventory. Creative mode costs nothing, and Unbreaking and `orewyn:player/damage-item` apply to `Damage`. A use with a cost counts the item as used and raises the advancement triggers of an item used on a block. A use with `Keep` or an empty hand raises those of a block used without an item.

```rust
use orewyn::blocks::{BlockUse, ItemCost};

/// An empty bucket fills from the upper half of a claimed block.
fn fill(used: BlockUse, item: &str) -> Option<ItemCost> {
    let fills = item == "minecraft:bucket" && used.cursor[1] > 0.5;
    fills.then(|| ItemCost::Becomes("minecraft:water_bucket".into()))
}
```

## Move blocks over ticks

A plugin can move blocks over several ticks, as a piston does ([ADR-0785](../../adr/ADR-0785-plugins-move-blocks-over-ticks.md)). Claim the block that starts the move, and `minecraft:moving_piston`, which holds each block on its way:

```toml
[plugin.blocks]
"minecraft:piston" = ["neighbour-change", "block-event"]
"minecraft:moving_piston" = ["moving-tick"]
```

A move has these steps.

1. Call `level.event(at, id, param)`. `#[orewyn::block_event]` runs with the other block events of the tick.
2. In the block event, call `level.can_move(at, id, param, to)` before you change blocks. `to` is the farthest block along the facing that the move fills or takes a block from. On `false`, return and change nothing ([protection](#protection-from-a-claimed-piston)).
3. Call `level.show_event(at, state, id, param)`. Clients then animate the arm of the piston.
4. Set each destination to `minecraft:moving_piston` with `level.set_flagged`, then `level.set_moving(at, &moving)`. Clients draw the block of `moving.state` as it slides.
5. In `#[orewyn::moving_tick]`, read `level.moving(at)`, add to `progress` and write it back. `level.push_entities(at, &moving, progress)` pushes what is in the way.
6. When the block arrives, call `level.remove_moving(at)` and set the block.

The plugin decides what moves, how fast, and what happens on arrival. Orewyn keeps the moving blocks, saves them with the world, sends them to clients and pushes entities.

A block entity travels with its block. Read it with `level.block_entity(from)` before the block leaves, put it in `moving.block_entity`, and write it back with `level.set_block_entity(at, nbt)` after you set the block.

```rust,ignore
let carried = level.block_entity(from)?;
level.set_flagged(to, holder, 324)?;
let mut moving = Moving::new(state, Side::East, true);
moving.block_entity = carried;
level.set_moving(to, &moving)?;
level.set_flagged(from, air, 82)?;
```

A hook also has `level.update_neighbours`, `level.notify`, `level.shape_update`, `level.shaped` and `level.drop_resources`, for the updates that a move sends itself.

Orewyn pushes mobs, loose items and experience orbs, and clients move their own players. A slime block throws what it pushes and a honey block carries what stands on it. Carts, boats, falling blocks and other entities stay where they are.

### Protection from a claimed piston

`level.can_move` is how a claimed piston raises `orewyn:block/piston` ([ADR-2548](../../adr/ADR-2548-a-claimed-piston-asks-before-it-moves.md)). If no plugin watches the event, it returns `true`. If a plugin watches, the first call raises the event and returns `false`. If no plugin cancels, the block event runs again one tick later, and the same call returns `true`. A cancelled move runs no more.

```rust,ignore
if !level.can_move(at, id, param, to)? {
    return Ok(());
}
level.show_event(at, state, id, param)?;
```

## Hold an item on a block

A player who holds the use key with a brush uses it over time. Claim `held-use` to follow that ([ADR-2117](../../adr/ADR-2117-a-plugin-holds-an-item-in-use-on-a-block.md)):

```toml
[plugin.blocks]
"minecraft:suspicious_sand" = ["held-use"]
```

Three handlers go with the claim:

- `#[orewyn::hold_use]` gets a click as `use_block` does (`used: BlockUse, item: &str`), also from a sneaking player, and before `use_block`. Return the most ticks that the use lasts, or `0` to leave the click alone.
- `#[orewyn::held_use]` runs in each later tick, with `at` the block that the player looks at now and `held: HeldUse` (`player`, `face`, `hand`, `ticks`). Return the durability that the item loses. Unbreaking, creative mode and `orewyn:player/damage-item` apply.
- `#[orewyn::held_use_ended]` runs when the hold ends: the player let go or clicked again, looked at a block that your `held-use` claims do not hold or out of reach, changed the item, died or left, or the ticks ran out. `at` and `held` are those of the last step.

```rust,ignore
#[orewyn::hold_use]
fn start(&mut self, ctx: &mut Ctx, level: &mut Level<'_>, at: BlockPos, used: BlockUse, item: &str) -> u32 {
    if item == "minecraft:brush" { 200 } else { 0 }
}

#[orewyn::held_use]
fn brush(&mut self, ctx: &mut Ctx, level: &mut Level<'_>, at: BlockPos, held: HeldUse, item: &str) -> u32 {
    // Vanilla brushes on every tenth tick, and the brush wears as it goes.
    u32::from(held.ticks % 10 == 5)
}
```

Other players see the use animation while it lasts. The server does not swing the arm. Hold only items that the client holds in use, such as a brush. With another item the client says nothing when the player lets go: while the key is down it clicks again every few ticks, and each click ends the hold and asks `hold_use` once more, but after the last click the hold goes on until the player looks away or the ticks run out. A use of the held item itself, such as eating it, does not happen while a hold lasts.

## Steps and falls

A claimed block hears of the players and mobs on it ([ADR-0811](../../adr/ADR-0811-plugin-blocks-feel-steps-and-falls.md)). `who` is an `orewyn::events::HitTarget`: a player, or an entity with its type, UUID and size. A spectator is not heard of.

- `stepped_on` comes in each tick that one is on the block, also while it stands still. `sneaking` is true for a player who sneaks.
- `fallen_on` comes once when one lands, with `fallen` the blocks that it fell. A jump is a fall of about 1.25 blocks. A player who may fly, and a fall that ends in water, raise none.
- Only the block under the middle of the feet hears of it.

The instance does nothing to the block by itself. This breaks it under a long fall:

```rust,ignore
use orewyn::blocks::Level;
use orewyn::events::HitTarget;
use orewyn::prelude::*;

#[orewyn::handlers(id = "acme:eggs")]
impl Eggs {
    #[orewyn::fallen_on]
    fn crush(&mut self, ctx: &mut Ctx, level: &mut Level<'_>, at: BlockPos, who: &HitTarget, fallen: f64) {
        let zombie = matches!(who, HitTarget::Entity(mob) if mob.kind == "zombie");
        if !zombie && fallen > 1.0 && level.destroy(at).is_err() {
            ctx.warn("the egg did not break");
        }
    }
}
```

## Station blocks

A plugin can run the work of a furnace, a brewing stand, an enchanting table, a smithing table, an anvil, a grindstone, a loom or a cartography table ([ADR-0563](../../adr/ADR-0563-plugins-run-station-blocks.md), [ADR-0675](../../adr/ADR-0675-plugins-run-smithing-tables-and-anvils.md), [ADR-0717](../../adr/ADR-0717-plugins-run-grindstones-and-the-core-runs-looms.md), [ADR-0746](../../adr/ADR-0746-hooks-for-looms-and-cartography-tables.md)), and the effects of a beacon or a conduit ([ADR-0669](../../adr/ADR-0669-plugins-give-the-effects-of-beacons-and-conduits.md)). The instance keeps the screen, the slots, the hoppers, the fuel and the saved progress. The plugin says what is made, how long it takes and what it costs.

| Claim in `[plugin.blocks]` | Block | Attribute | The plugin returns |
|---|---|---|---|
| `smelt` | furnace, blast furnace, smoker | `#[orewyn::smelt]` | `Option<Smelted>`: the result, the ticks and the experience |
| `brew` | brewing stand | `#[orewyn::brew]` | `Option<Brewed>`: the three bottles and the ticks |
| `enchant` | enchanting table | `#[orewyn::enchant_offers]` | `[Option<EnchantOffer>; 3]`: the level, the price and the result of each button |
| `smith` | smithing table | `#[orewyn::smith]` | `Option<Item>`: the result |
| `forge` | anvil, chipped anvil, damaged anvil (claim each) | `#[orewyn::forge]` | `Option<Forged>`: the result, the levels and how many of the addition are used up |
| `grind` | grindstone | `#[orewyn::grind]` | `Option<Ground>`: the result and the experience |
| `weave` | loom | `#[orewyn::weave]` | `Option<Item>`: the banner |
| `chart` | cartography table | `#[orewyn::chart]` | `Option<Charted>`: copy, scale or lock |
| `beacon` | beacon | `#[orewyn::beacon]` | `Vec<Gift>`: the effects and who gets them |
| `conduit` | conduit | `#[orewyn::conduit]` | `Vec<Gift>`: the same |

```toml
[plugin.permissions]
request = ["host:blocks/behaviour", "host:log/write"]

[plugin.blocks]
"minecraft:furnace" = ["smelt"]
"minecraft:enchanting_table" = ["enchant"]
```

```rust,ignore
use orewyn::blocks::{EnchantOffer, Level, Smelted};
use orewyn::prelude::*;

#[orewyn::handlers(id = "acme:stations")]
impl Stations {
    #[orewyn::smelt]
    fn smelt(&mut self, _: &mut Ctx, _: &mut Level<'_>, _: BlockPos, input: &Item) -> Option<Smelted> {
        (input.id() == "minecraft:cobblestone").then(|| Smelted {
            becomes: Item::new("diamond"),
            time: 100,
            experience: 1.0,
        })
    }

    #[orewyn::enchant_offers]
    fn offers(&mut self, _: &mut Ctx, _: &mut Level<'_>, _: BlockPos, _: PlayerHandle, item: &Item, _seed: u32) -> [Option<EnchantOffer>; 3] {
        let first = (item.id() == "minecraft:stick").then(|| EnchantOffer {
            needs: 1,
            levels: 1,
            lapis: 1,
            becomes: Item::new("blaze_rod"),
        });
        [first, None, None]
    }
}
```

The `brew` handler has the arguments `ingredient: &Item` and `bottles: &[Option<Item>; 3]` after `at`. `level` reads and writes blocks as in the other hooks, for example to count bookshelves.

The `smith` handler has the argument `items: &[Option<Item>; 3]` after `at`: the template, the base and the addition that are there, one of each. The `forge` handler has `forging: &Forging`:

```rust,ignore
#[orewyn::forge]
fn forge(&mut self, _: &mut Ctx, _: &mut Level<'_>, _: BlockPos, forging: &Forging) -> Option<Forged> {
    let emerald = forging.addition.as_ref()?.id() == "minecraft:emerald";
    (emerald && forging.input.id() == "minecraft:stick").then(|| Forged {
        becomes: Item::new("blaze_rod"),
        levels: 2,
        used: 1,
    })
}
```

The `grind` handler has the argument `items: &[Option<Item>; 2]` after `at`: the top and the bottom slot, each with its count.

```rust,ignore
#[orewyn::grind]
fn grind(&mut self, _: &mut Ctx, _: &mut Level<'_>, _: BlockPos, items: &[Option<Item>; 2]) -> Option<Ground> {
    let [Some(top), None] = items else {
        return None;
    };
    (top.id() == "minecraft:iron_sword").then(|| Ground {
        becomes: Item::new("emerald"),
        experience: 7,
    })
}
```

The `weave` handler has `items: &[Option<Item>; 3]` (the banner, the dye and the pattern item, one of each) and `pattern: &str`, the ID of the chosen pattern, after `at`. The `chart` handler has `items: &[Option<Item>; 2]`: the map and what is beside it.

```rust,ignore
#[orewyn::chart]
fn chart(&mut self, _: &mut Ctx, _: &mut Level<'_>, _: BlockPos, items: &[Option<Item>; 2]) -> Option<Charted> {
    match items[1].as_ref()?.id() {
        "minecraft:paper" => Some(Charted::Scale),
        "minecraft:map" => Some(Charted::Copy),
        "minecraft:glass_pane" => Some(Charted::Lock),
        _ => None,
    }
}
```

A claimed block has no vanilla recipes or offers: what the plugin does not make, the station does not make. Fuel is still what the game says.

To claim a campfire, claim `"minecraft:campfire"` or `"minecraft:soul_campfire"` with `smelt`.

For the recipes of the instance, those of other plugins included, request `host:recipes/read` and call `ctx.cooking_recipe(Cooker::Furnace, input.id())`. It answers `Option<Smelted>` for `Furnace`, `BlastFurnace`, `Smoker` or `Campfire` ([what is in it](events.md#recipes)).

- The plugin is asked about a furnace's input or a stand's ingredient and bottles when they differ from what it was asked about. A working station keeps the answer, so do not wait for something in the world to change. An idle one asks again when a slot changes. A call that fails is made again after 5 seconds.
- A campfire asks when a player puts an item on it, for the time, and again when the item is done, for what drops. `none` at the start leaves the item in the hand. `none` at the end drops the item as it was. A campfire gives no experience. A call that fails at the end is made again after 100 ticks of fire.
- Fuel of a stand never goes into a bottle slot from a hopper.
- A furnace keeps the experience of what it cooked, up to 1000 points for each item, until a player takes the output, also over a restart.
- A claimed stand takes any item into its ingredient and bottle slots, one into each bottle slot. A shift click puts an item that does not stack into a bottle slot first.
- The enchanting table is asked again at each change of its screen and at the press. Give the same offers for the same item and seed, or the player pays for another offer than the one shown.
- The smithing table and the anvil ask at each click and each change of their screen. Give the same answer for the same arguments, or the player gets nothing for the click.
- A take from a claimed smithing table uses up one of each item. A shift click repeats while the items stay the same.
- A take from a claimed anvil uses up the whole input, the levels and `used` of the addition; `used: 0` keeps it. The anvil wears as usual. The levels are at least 1, and a creative player pays none. A client says "Too Expensive!" from 40 levels on, but lets the player take the result.
- The grindstone asks at each click and each change of its screen. Give the same result for the same stacks. The experience can differ each time, for example from a random draw: a take drops the experience of the answer for that click.
- A grindstone takes only items that wear or have an enchantment. A take uses up both slots whole and drops the experience as orbs at the block, at most 1000 points. A shift click takes the result once.
- A grindstone that no plugin claims makes nothing.
- A loom takes banners, dyes and pattern items, and offers the patterns that the client shows. It offers none for a banner with six layers. The plugin is asked about the chosen pattern only. A take uses up one banner and one dye.
- A cartography table takes a saved map, and paper, an empty map or a glass pane. The instance keeps the maps: it shows no result for a map that the save does not hold, or that cannot be scaled or locked. A take uses up one of each.
- The loom and the cartography table ask at each click and each change of their screen. Give the same answer for the same arguments.
- A smithing table or anvil that a plugin opens with no block keeps the rules of the instance. A cartography table with no block makes nothing.
- The client lets a player press button 1, 2 or 3 only with that many lapis lazuli and the level `needs`, even if the press takes less. The button names the first enchantment of the result.

### Beacons and conduits

The instance keeps the pyramid, the beam, the water and frame, the screen with its payment and powers, the saved block entity and the sounds. The plugin says what is given:

```rust,ignore
use orewyn::blocks::{Beacon, Gift, Level, Nearby};
use orewyn::prelude::*;

#[orewyn::handlers(id = "acme:beacons")]
impl Beacons {
    #[orewyn::beacon]
    fn beacon(&mut self, _: &mut Ctx, _: &mut Level<'_>, at: BlockPos, beacon: &Beacon, near: &[Nearby]) -> Vec<Gift> {
        let Some(power) = &beacon.primary else {
            return Vec::new();
        };
        let range = f64::from(beacon.layers) * 10.0 + 10.0;
        near.iter()
            .filter(|n| (n.feet.x - f64::from(at.x)).abs() <= range && (n.feet.z - f64::from(at.z)).abs() <= range)
            .map(|n| Gift::new(n.player, power, 0, 220))
            .collect()
    }

    #[orewyn::conduit]
    fn conduit(&mut self, _: &mut Ctx, _: &mut Level<'_>, _: BlockPos, _frame: u8, near: &[Nearby]) -> Vec<Gift> {
        near.iter()
            .filter(|n| n.wet)
            .map(|n| Gift::new(n.player, "conduit_power", 0, 260))
            .collect()
    }
}
```

- A beacon asks every 80 ticks while its beam reaches the sky and it has a layer, also before a player paid. A conduit asks every 40 ticks while 16 or more frame blocks surround it in water.
- `near` holds the living players who are not spectators within 128 blocks in x and z, at any height. A gift for another player is dropped, as is one with an unknown effect or a duration outside 1 to 12,000 ticks. An instant effect acts once.
- A beacon or conduit that no plugin claims gives nothing. A failed call gives nothing until the next look.

## Containers with a loot table

A chest of a structure holds a loot table until its contents are needed. Claim `loot` to say what fills it ([ADR-1620](../../adr/ADR-1620-plugins-claim-the-loot-of-containers.md)). Claim the block, such as `minecraft:chest` or `minecraft:barrel`. For a chest or hopper minecart or a chest boat, claim its type, such as `minecraft:chest_minecart`.

```rust,ignore
#[orewyn::fill_loot]
fn fill_loot(&mut self, _: &mut Ctx, _: &mut Level<'_>, _: BlockPos, fill: &ContainerFill) -> Option<ContainerLoot> {
    Some(ContainerLoot { luck: fill.asked.luck + 1.0, ..fill.asked.clone() })
}
```

The handler is asked before the container is first used: a player opens it, a hopper or dropper moves items, it breaks or a plugin writes to it. `fill.asked` holds the table and seed of the container and the luck of `fill.opener`. The instance fills the container with what you return, spread over the free slots as vanilla does, and gives the opener the advancement trigger for container loot. `None` leaves the table on the container. Without a claim the container keeps its table.

`ctx.fill_loot(world, at, loot, opener)` and `ctx.fill_entity_loot(world, uuid, loot, opener)` fill a container yourself (`host:loot/write`). No claim is needed. `None` for `loot` takes the table of the container.

Limits:

- A plugin call cannot ask another plugin. `level.container` of a claimed container that is not filled yet answers it without the loot, and the claimant is asked right after the call.
- `level.destroy` of such a container does not ask.
- A treasure or explorer map points to its structure, and the generator of the world searches for it in the tick ([ADR-3185](../../adr/ADR-3185-loot-searches-for-its-maps-in-the-tick.md)). No biome preview is drawn on it, and a map of `ctx.roll_loot` stays blank.

## Scheduled ticks

A repeater on its way, sand about to fall and water about to flow each wait for a scheduled tick. A plugin that copies or moves blocks reads those ticks and schedules them at the new place, as vanilla's `/clone` does ([ADR-0823](../../adr/ADR-0823-plugins-read-and-schedule-ticks.md)):

```rust,ignore
let mut ticks = ctx.scheduled_ticks(world, &[[0, 0]])?; // chunk positions
ticks.retain(|t| in_the_box(t.at));
for tick in &mut ticks {
    tick.at = moved(tick.at);
}
ctx.build(to, blocks, block_entities, true)?; // the blocks first
ctx.schedule_ticks(to, ticks)?;
```

- `ctx.scheduled_ticks` needs `host:blocks/read`, and `ctx.schedule_ticks` needs `host:blocks/write`. No claim is needed.
- A `ScheduledTick` has the position, the `delay` in ticks, vanilla's `priority` from -3 to 3 and `fluid`, which says whether it is the fluid's tick or the block's.
- A delay counts from the tick that the handler reads, so a copy made in one handler acts in the same tick as its source.
- A tick is for the block or fluid that is at the position when it is scheduled. One that already waits there stays. Where no chunk is loaded nothing happens.
- `ctx.schedule_ticks` waits for the builds before it. Their delays then count from the tick that writes them, so the copy of a large build acts that much later than its source. Each tick counts towards the 32,768 blocks of a tick.

## Block entities

The hook `block-entity-tick` calls you in every game tick for each claimed block that has a block entity, such as a hopper or a crafter, while a player keeps it active. A block that was there before your plugin started ticks too. The hook replaces the core's own tick of a hopper and a daylight detector ([ADR-0820](../../adr/ADR-0820-plugins-run-block-entities.md)).

### Spawners

The instance runs no monster spawners. A plugin runs them with `"minecraft:spawner" = ["block-entity-tick"]`, as [`fallow:mobs/spawners`](https://github.com/orewyn/fallow/tree/main/plugins/fallow-mobs#monster-spawners) does. The hook does all of it:

- `level.block_entity(at)` gives the settings of the spawner, and `level.set_block_entity` writes them. `orewyn::nbt::read_unnamed` and `write_unnamed` read and write the bytes.
- `level.spawn_natural(kind, feet, yaw, data, light)` spawns a mob of the instance. It keeps the spawn rules of its type, or the `light` limits of the spawn data, and gets its spawn gear. The answer is `false` where the mob cannot appear. It needs `host:entities/write`.
- `level.count_entities(kind, min, max)` counts the entities of a type in a box. It needs `host:entities/read`.
- `level.effect(at, 2004, 0)` shows the smoke, and `level.event(at, 1, 0)` starts the spinning mob again.

The mob is vanilla's, not your plugin's. The provider of the world's mobs moves it, and the world saves it. `test/plugins/spawner` is a small example.

### Spawner minecarts

A [spawner minecart](data.md#loose-items-and-minecarts) is no block, so no hook runs its spawner. Call `ctx.visit(world, pos)` from your tick or a command to get the same `level` at the end of the tick, in `#[orewyn::visited]`:

```rust,ignore
use orewyn::blocks::Level;
use orewyn::prelude::*;

#[orewyn::handlers(id = "acme:carts")]
impl Carts {
    #[orewyn::visited]
    fn visited(&mut self, _: &mut Ctx, level: &mut Level<'_>, at: BlockPos) {
        // Count and spawn here, as in `block_entity_tick`.
    }
}
```

Your plugin must claim a block hook, such as `"minecraft:spawner" = ["block-entity-tick"]`, and needs the permissions `host:blocks/behaviour` and `host:blocks/write`. The position need not hold a claimed block. When a mob appeared, call `ctx.restart_spawner(world, &cart)` so that the mob in the cage of the cart spins from the start. `test/plugins/spawner` runs a cart in `src/cart.rs`.

### Entities on a block

`level.entities_on(at, which, min, max)` counts the entities that press the block at `at`, as a pressure plate, a button or a tripwire reads them. The box is in blocks from the lowest corner of the block. `which` is `Pressing::All`, `Living`, `Arrows`, `Minecarts` or `Standing`. It needs `host:entities/read`.

```rust
use orewyn::blocks::{Level, Pressing};
use orewyn::prelude::*;

fn weight(level: &mut Level<'_>, at: BlockPos) -> Result<u32, Error> {
    level.entities_on(at, Pressing::All, [0.0625, 0.0, 0.0625], [0.9375, 0.25, 0.9375])
}
```

Only a block that you claim with `entity-contact` has entities to count. Ask in that hook or in a scheduled tick of the block. The hook also runs for an entity that passed through the block within one tick, which counts until the next tick. Pressure plates, buttons and detector rails hear only of what is in them.

### Containers

In a hook, `level.container` reads a container block and `level.set_container` writes it. Both apply at once, in the order of your other writes, and comparators react. They need `host:inventory/read` and `host:inventory/write`. Use them in a hook in place of `ctx.container`, which answers as of the start of the tick.

`ctx.crafting_recipe` says what a grid of 4 or 9 cells crafts and what stays in it. It needs `host:recipes/read`. Vanilla's recipes are there only when a plugin turned them on.

```toml
[plugin.permissions]
request = ["host:blocks/behaviour", "host:inventory/read", "host:inventory/write", "host:recipes/read", "host:log/write"]

[plugin.blocks]
"minecraft:crafter" = ["block-entity-tick"]
```

```rust
use orewyn::blocks::Level;
use orewyn::prelude::*;

/// Moves one item of the first slot from the container above into an empty container below.
fn pull(level: &mut Level<'_>, at: BlockPos) -> Result<(), Error> {
    let above = BlockPos::new(at.x, at.y + 1, at.z);
    let below = BlockPos::new(at.x, at.y - 1, at.z);
    let from = level.container(above)?;
    let Some((slot, item)) = from.slots.first() else {
        return Ok(());
    };
    if !level.container(below)?.slots.is_empty() {
        return Ok(());
    }
    let left = (item.amount() > 1).then(|| item.clone().count(item.amount() - 1));
    // The destination first: where that write fails, the item stays.
    level.set_container(below, &[(0, Some(&item.clone().count(1)))])?;
    level.set_container(above, &[(*slot, left.as_ref())])
}
```

All the ticks of one world come in one call, with one deadline and one limit of 32,768 writes. Keep the work of each block small. A trap keeps the writes that were made before it, and a paused plugin leaves its blocks still.

Your plugin decides the rules of each side of a container, such as which slot of a furnace takes fuel. Keep your own cooldowns. 

Where no container block is at a position, `level.container` and `level.set_container` reach the chest or hopper minecart or the chest boat that is in that block, as the core's hoppers do. The oldest one answers when there are several. One that still holds a loot table answers without the loot, and the [claimant](#containers-with-a-loot-table) is asked right after the call. Outside a hook, reach its slots with `ctx.fetch_item_slots` and `ctx.set_item_slot`.

For the slot rules of vanilla, `ctx.item_properties` says whether an item is furnace fuel, whether a brewing stand takes it as fuel, bottle or ingredient, and whether a jukebox plays it.

### Containers without a screen

`level.container`, `level.set_container`, `ctx.container`, `ctx.set_container` and `ctx.clear_container` also reach the blocks that hold items and have no screen ([ADR-2541](../../adr/ADR-2541-plugins-reach-containers-without-a-screen.md)):

| Block | Slots | What a write does |
|---|---|---|
| Jukebox | 1 | A disc starts its song; an empty slot stops it |
| Shelf | 3 | Players see the items |
| Chiseled bookshelf | 6, each holds one item | The block shows which slots are full |
| Decorated pot | 1 | The pot holds the stack |
| Campfire | 4, each holds one item | New food starts to cook; a lit campfire drops what it becomes |
| Composter | 1 | See below |

A composter holds nothing until it is ready. Then its slot holds one bone meal, and an empty slot takes it out. Write one compostable item to the empty slot to compost it, by the rules of the composter's provider. A write fails while the composter is full, and for an item that does not compost, so you keep the item. In a block hook, the item is composted after the call, and one composter takes one item in each call. An item that the composter no longer takes by then drops at the composter. Where a plugin claims [`compost`](#composters), it decides instead: a write takes any single item, also into a full composter. A `compost` hook cannot write into a claimed composter.

As with a furnace, your plugin decides which items go where: the core does not stop a stone in a jukebox.

## Dispensers

A block with the claim `dispense` says what a dispenser that faces it does with an item ([ADR-2748](../../adr/ADR-2748-plugins-say-what-a-dispenser-does-to-a-block.md)). The hook runs for every item that the dispenser gives out, before the dispenser's own behaviour. A dropper does not call it.

`facing` is the way the dispenser faces: down, up, north, south, west or east. The dispenser is one block from `at` the other way. Return `None` to let the dispenser do what it does for any block. Return a cost when you used the item:

| `ItemCost` | What is lost |
|---|---|
| `Keep` | Nothing |
| `UseOne` | One item |
| `Damage(n)` | `n` durability of the tool, which breaks when it has none left |
| `Becomes(id)` | One item, and it gets the item `id`, such as `minecraft:honey_bottle`. An ID of no item costs nothing |

Players hear the click of the dispenser and see its smoke. Do not write the slots of the dispenser in this hook: the cost says what changes. A failed call or a paused plugin counts as `None`.

```rust
use orewyn::blocks::{ItemCost, Level};
use orewyn::prelude::*;

/// Shears carve a claimed pumpkin.
fn carve(level: &mut Level<'_>, at: BlockPos, carved: BlockState, item: &str) -> Option<ItemCost> {
    if item != "minecraft:shears" {
        return None;
    }
    level.set(at, carved).ok()?;
    Some(ItemCost::Damage(1))
}
```

### Run a dispenser yourself

A plugin that claims the dispenser must still run what others claim of the block in front ([ADR-4071](../../adr/ADR-4071-a-plugin-asks-what-a-claim-does-to-its-dispenser.md)). Ask for it:

- `level.ask_dispense(front, facing, item)` asks the claim `dispense` of the block at `front`. `facing` is the way your dispenser faces.
- `level.ask_build(front, head)` does what a dispenser does with a carved pumpkin or a skull. A plugin that claims `build` of the head is asked first, then the core, which makes the wither. The block at `front` must be empty, and you give the state of the head with its rotation.

Another plugin cannot be called while yours runs. The answer comes in a further call, in the same tick:

| Handler | Answer |
|---|---|
| `#[orewyn::dispense_answered]` | `Some(Dispense::Used(cost))` to pay, `Some(Dispense::Refused)` to keep the item, `None` to do what your dispenser does with it |
| `#[orewyn::build_answered]` | `true` if something was built, which uses up the head |

`at`, `facing`, `item` and `head` are those of the question. Read the dispenser again before you write it, because the claim may have changed blocks. Bone meal needs no question: `ctx.bone_meal` already reaches the claim `bone-meal`.

```rust,ignore
#[orewyn::scheduled_tick]
fn give_out(&mut self, _ctx: &mut Ctx, level: &mut Level<'_>, at: BlockPos) -> Result<(), Error> {
    // North: one block before the dispenser.
    let front = BlockPos::new(at.x, at.y, at.z - 1);
    level.ask_dispense(front, 2, "minecraft:shears")
}

#[orewyn::dispense_answered]
fn gave_out(
    &mut self,
    _ctx: &mut Ctx,
    level: &mut Level<'_>,
    at: BlockPos,
    facing: u8,
    item: &str,
    answer: Option<Dispense>,
) -> Result<(), Error> {
    match answer {
        Some(Dispense::Used(cost)) => self.pay(level, at, facing, &cost),
        Some(Dispense::Refused) => Ok(()),
        _ => self.throw_out(level, at, facing, item),
    }
}
```

A call asks at most 256 questions, and answers lead to at most 8 more calls in a row. The test plugin `test/plugins/dispensing` runs a dispenser this way.

## Build a mob from blocks

A block with the claim `build` is the head of a pattern, such as the carved pumpkin of a golem ([ADR-3055](../../adr/ADR-3055-plugins-build-mobs-of-blocks.md)). The hook runs when a player sets the block, and when a dispenser sets a carved pumpkin or a wither skeleton skull into air. It runs before the core builds the wither. The core builds no golem.

```toml
[plugin.blocks]
"minecraft:carved_pumpkin" = ["build"]
```

Return `true` when you took the head. The core then builds nothing, and a dispenser uses up its item. Return `false` for a pattern that is not yours, and the core builds the wither of it, or nothing.

`head` is the state of the head. A dispenser has not set it, so read the block at `at` as `head` and not with `level.get`. `player` is who set it, or `None` for a dispenser.

The world border and spawn protection keep a player from some blocks. Ask `level.can_change(at)` for each block of the pattern before you change any. When one fails, change nothing and return `true`.

Outside `#[orewyn::built]`, ask `ctx.can_build(player, at)`. It needs `host:players/state` and can run in decide. It answers as the core does for the player's hand: it is `false` in adventure and spectator mode, out of reach, outside the world border and under spawn protection. Ask it before you act on an `orewyn:player/dig` that you cancel, because the core does not check a cancelled dig.

```rust,ignore
#[orewyn::built]
fn built(&mut self, ctx: &mut Ctx, level: &mut Level<'_>, at: BlockPos, head: BlockState, player: Option<PlayerHandle>) -> bool {
    // Look for your pattern around `at`, remove its blocks and summon the mob.
    self.golem(ctx, level, at, head).unwrap_or(false)
}
```

`ctx.summon` takes the data of the mob, such as the `weather_state` of a copper golem. It needs `host:entities/write`. The claim does not ask for commands, pistons or plugins that set a head: claim `placing` for those.

`ctx.summon` tells no advancement of the mob. So that a `minecraft:summoned_entity` advancement of a data pack counts it, call `ctx.raise_summoned_entity(player, "iron_golem")` for each player near the mob. It needs `host:progress/write`. The core's own golem tells the players at most 5 blocks from its box, and its wither those at most 50 blocks away. `ctx.players_near` finds them and needs `host:players/read`:

```rust,ignore
for player in ctx.players_near(level.world(), feet, 5.0)? {
    ctx.raise_summoned_entity(player.handle, "iron_golem")?;
}
```

## Beds, job blocks and bells

A mob can hold a bed, a job block or a bell, so that no other mob takes it ([ADR-0734](../../adr/ADR-0734-plugins-claim-points-of-interest.md)). Name the mob by its UUID and the block by its position. Both need `host:blocks/write`. A bed is its head.

```rust
use orewyn::Uuid;
use orewyn::prelude::*;

fn take_bed(ctx: &mut Ctx, world: WorldHandle, mob: Uuid, head: BlockPos) -> Result<Ticket, Error> {
    ctx.claim_point(world, mob, head)
}
```

The answer arrives in the next tick at `#[orewyn::point_claimed]` as an `Answer<bool>` with the same ticket. It is `false` when another mob holds the point, the block takes no claim, its chunk is not loaded or there is no such living mob in that world. A bell takes 32 mobs.

The mob keeps the point over restarts, in the form that a villager of vanilla reads. It is free again when:

- you call `ctx.release_point(world, mob, at)`
- the mob dies or is removed
- the block stops being that point
- the mob takes another of the same sort: it holds at most one bed, one job block and one bell

A mob that leaves memory with its chunk keeps its point. A plugin claims and releases at most 1024 times in one tick.

## Cost

The cost of 10,000 crops against the native rules is in [performance](../../design/performance.md#crops-that-a-plugin-grows).
