# loam-redstone

The parity redstone engine of `vanilla:redstone`: dust, torches, repeaters, comparators, levers,
buttons, pressure plates, lamps, doors, trapdoors, fence gates and TNT, with vanilla's update
order and tick timing. It depends on `loam-world` only. Design:
[redstone](../../docs/design/redstone.md).

## API

| Item | Use |
|---|---|
| `Redstone` | The engine of one block registry. Immutable; one method for each block hook of vanilla |
| `Host` | What the world must provide: states, `setBlock`, updates, scheduled ticks, a few facts about blocks and entities |
| `signal` methods of `Redstone` | `signal`, `direct_signal`, `best_neighbor_signal`, `has_neighbor_signal`, `has_quasi_signal` |
| `TorchToggles` | The torch history of a world or region, for burnout |

## Tests

`cargo test -p loam-redstone` runs each circuit of `tests/cases/` in an in-memory world and
compares it, tick by tick, with `tests/recordings/`, which holds what the vanilla server did.
It needs `cargo xtask extract-data` once.

To add or change a circuit, edit the case and record it again:

```sh
cargo xtask behaviour-record --accept-eula
```

`cargo bench -p loam-redstone --bench redstone` measures long lines and many clocks.
