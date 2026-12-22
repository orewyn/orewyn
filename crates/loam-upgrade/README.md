# loam-upgrade

`vanilla:upgrade`: brings Java Edition world data from 1.18 (DataVersion 2860) to the current DataVersion, as the vanilla server does ([ADR 0134](../../docs/adr/0134-the-world-upgrade-contract.md)).

## API

- `VanillaUpgrade::new(target)` implements `loam_world::provider::WorldUpgrader`; `upgrade_nbt` works on a `NbtCompound` in place.
- `UpgradeError` names the DataVersion step and the key that failed.

## Adding a step

Add `src/fixers/v<DataVersion>_<name>.rs` with a `pub(crate) const FIXER: Fixer`, and list it in `src/fixers/mod.rs` in DataVersion order. A step fills only the hooks it needs: `chunk`, `level`, `block_entity`, `item`. The walk over block entities and nested items is shared.

## Tests

Unit tests for each step, a property test that upgrading in two parts equals upgrading at once, and parity tests against reference upgrades (`cargo xtask reference-upgrades`), which pass with a message when the references are missing. The fuzz target is `upgrade_nbt`.
