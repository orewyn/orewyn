# loam-blocks

Purpose: `vanilla:blocks`, the block behaviour of vanilla: placement states, shape updates, support rules, hardness. Native ([ADR 0194](../../docs/adr/0194-the-block-behaviour-contract.md)).

Public API:

- `VanillaBlocks::load(vanilla_dir)`: reads `data/vanilla/<version>`; implements `loam_world::behaviour::BlockBehaviour`.
- `VanillaBlocks::family_of(block)`: the family that `coverage.txt` names.
- `Data`, `LoadError`.

Adding a family: implement `family::Family` in a module under `src/families/`, add its Java class to `families::TABLE`, and update the rows of `coverage.txt`.

Known differences from vanilla: walls treat every sturdy face as full cover; rails do not turn into corners; a chest does not join a second chest; only full cubes are refused where a player stands.

Data: `cargo xtask extract-data` writes `reports/behaviour.json`.

Must not depend on: the kernel, the edge or the host.
