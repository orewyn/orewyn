<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../../../../docs/brand/orewyn-wordmark-on-dark.svg">
  <img alt="Orewyn" src="../../../../docs/brand/orewyn-wordmark-on-light.svg" width="160">
</picture>

# orewyn::vanilla

Purpose: the first-party vanilla providers, which make an Orewyn world behave like a Java Edition world. One module for each provider or engine ([ADR-0312](../../../../docs/adr/ADR-0312-four-crates.md)). What stays in the core is in [orewyn-behaviour](../../../orewyn-behaviour/README.md) and re-exported here; what leaves for plugins ([what the core is](../../../../docs/design/core.md)) has its code here:

| Module | What it is |
|---|---|
| `blocks` | `vanilla:blocks`: placement states, shape updates, support rules |
| `spawning` | `vanilla:spawning`: the natural spawn cycle and despawning ([ADR-0275](../../../../docs/adr/ADR-0275-the-spawn-cycle.md)) |
| `mobs` | `vanilla:mobs`: the vanilla mobs that act, on shared behaviours ([AI design](../../../../docs/design/ai.md#vanilla-mobs)) |
| `redstone` | The parity redstone engine of `vanilla:redstone`, on its own `Host` trait |

These modules depend on `orewyn_shared::world` and `orewyn-behaviour`. Must not depend on the protocol, the network, the storage formats, the kernel, the plugin model or the host. Besides that, `blocks` uses `light`, `physics` and `rules`, `blocks` and `spawning` use `worldgen` for the Java random sources and the block state registry. `cargo xtask check` enforces both (step "layering").

Tests: unit tests next to the code, and integration tests in `crates/orewyn/tests/it/vanilla/`. Most need the vanilla data (`cargo xtask extract-data`).

## `blocks`

Purpose: `vanilla:blocks`, the block behaviour of vanilla: placement states, shape updates, support rules, hardness. Native ([ADR-0158](../../../../docs/adr/ADR-0158-the-block-behaviour-contract.md)).

Public API:

- `VanillaBlocks::load(vanilla_dir)`: reads `data/vanilla/<version>`; implements `orewyn_shared::world::behaviour::BlockBehaviour`.
- `VanillaBlocks::family_of(block)`: the family that `src/blocks/coverage.txt` names.
- `Data`, `LoadError`.

Adding a family: implement `family::Family` in a module under `src/blocks/families/`, add its Java class to `families::TABLE`, and update the rows of `src/blocks/coverage.txt` and of the block table of the vanilla audit.

Blocks that fall (`families/falling.rs`) fall, land, turn into concrete and crack as in vanilla. A block that breaks on landing drops nothing yet, and scaffolding is not extended by placing against it.

Known differences from vanilla: walls treat every sturdy face as full cover; rails do not turn into corners; a chest does not join a second chest; only full cubes are refused where a player stands.

Data: `cargo xtask extract-data` writes `reports/behaviour.json`.

Must not depend on: the kernel, the edge or the host.

## Block cases

`tests/blocks/cases/` holds what a creative player does with blocks, and `tests/blocks/recordings/` what the vanilla
server did ([ADR-0211](../../../../docs/adr/ADR-0211-block-cases-are-recorded-from-vanilla.md)). The runner is in
`orewyn`, so each case goes through a real instance:

```sh
cargo nextest run -p orewyn block_cases
```

A case is one JSON file. Positions are relative: the layer `y = -1` is stone and the player stands at
`(0.5, 0, -3.5)`, so what it clicks or breaks must be within reach of there.

```json
{
  "blocks": [{"at": [3, 0, 0], "state": "minecraft:stone"}],
  "steps": [
    {"do": "use", "item": "minecraft:oak_stairs", "against": [0, -1, 0], "face": "up", "yaw": 0, "pitch": 30},
    {"do": "break", "at": [0, 0, 0]},
    {"do": "step", "ticks": 5},
    {"do": "random", "at": [3, 0, 0], "times": 200}
  ]
}
```

`air` uses an item in the air, as a bucket is used. `use` without an `item` is a click with the empty hand; `cursor` and `sneak` are optional. `"ignore": ["age"]` leaves
out a property that vanilla draws at random, which the recorder writes as its default. The recordings are committed. No task records new ones.

## `redstone`

The parity redstone engine of `vanilla:redstone`: dust, torches, repeaters, comparators, levers,
buttons, pressure plates, lamps, doors, trapdoors, fence gates and TNT, with vanilla's update
order and tick timing. It depends on `orewyn_shared::world` only. Design:
[redstone](../../../../docs/design/redstone.md).

### API

| Item | Use |
|---|---|
| `Redstone` | The engine of one block registry. Immutable; one method for each block hook of vanilla |
| `Host` | What the world must provide: states, `setBlock`, updates, scheduled ticks, a few facts about blocks and entities |
| `signal` methods of `Redstone` | `signal`, `direct_signal`, `best_neighbor_signal`, `has_neighbor_signal`, `has_quasi_signal` |
| `TorchToggles` | The torch history of a world or region, for burnout |

### Tests

`cargo test -p orewyn --test redstone` runs each circuit of `tests/redstone/cases/` in an in-memory world and
compares it, tick by tick, with `tests/redstone/recordings/`, which holds what the vanilla server did.
It needs `cargo xtask extract-data` once.

The recordings are committed. No task records new ones.

`cargo bench -p orewyn --bench redstone` measures long lines and many clocks.
