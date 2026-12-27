# Milestone: inventories

This is the prompt for the inventories milestone. It follows the roadmap entry "Inventories, items, crafting, containers". A potting shed is where tools and seeds are kept and put together.

Status: planned on 2026-12-21, partly built on 2026-12-22. Built: the item stack, the inventory with every click type, `give` and `clear`, player data, chests (single and double, sneaking keeps them apart), barrels, shulker boxes, ender chests, hoppers, dispensers and droppers as storage, the three furnaces, campfires, stonecutter, cartography copies, scaling and locking maps ([ADR-0258](../adr/ADR-0258-scaling-and-locking-maps.md)), crafting with the dyeing and special recipes, tool speed and wear, cancellable clicks, opening, crafting and dragging, a close event, bundles ([#1335](https://github.com/orewyn/orewyn/issues/1335)), menus beside the inventory, the experience of players with what furnaces pay when their output is taken, and the `inventory-click` and `furnaces` benchmarks. Open: map extending and armour trims (the full survival milestones); and a check with vanilla and with a vanilla client (unverified). Written before the milestones under it were built: check it against what they built, and against the [roadmap](../design/roadmap.md), before you start.

---

You are a senior Rust engineer. You build the inventories milestone of orewyn, on top of the breaking and placing milestone. Read `AGENTS.md`, `docs/design/`, the skills in `skills/` and the earlier milestone prompts first. The rules, checks and principles of earlier milestones still apply. This prompt adds to them and does not repeat them.

Goal: a player has a survival inventory, uses chests, crafting and furnaces as in vanilla, and keeps items across restarts; plugins see and can stop what happens in real containers.

Project context:

- [client events](client-events.md) gave plugins menus: a generic container with named items, click and close events. A menu is not an inventory, and a click never moves an item.
- The breaking and placing milestone has a minimum item registry and the creative hotbar.
- Item data in 26.x is data components. Read the current classes before you design the stack type.

## Can start

- After the breaking and placing milestone. The item stack model and its codec can start after the overworld milestone.

## Scope

In scope:

- Item stacks with data components, with limits on size and depth for data from a client.
- The player inventory, armour, off hand and cursor; every click type; the state ID and resync.
- Containers: chests (single and double), barrels, shulker boxes, ender chest, hoppers, dispensers and droppers as storage, furnaces of all three kinds with fuel and smelting, the campfire.
- Crafting from the vanilla recipe data, stonecutter and cartography as recipe stations.
- Tools: break speed, tool durability, correct-tool rules.
- Player data: inventory, ender chest and selected slot in the vanilla format. Anvil block entity items.
- Events for real inventories and containers: open, click, drag, close, craft. Open, click, drag and craft are cancellable.
- Menus of the client events milestone beside a real inventory: the player's own slots show under the menu, and no click moves an item in or out of it.

Out of scope:

- Items on the ground (the entities milestone); until then an item that vanilla would drop goes to the inventory, and is deleted with a warning log when it is full. Mark it `ponytail:`.
- Enchanting, anvil, smithing and brewing (the loot and stations milestone). Recipe book (the advancements milestone). Trading (the villagers and raids milestone).

## Design and rules

- The instance owns every inventory. A client click is a request: the instance computes the result and resyncs on a mismatch. No item is ever created from client data, except in creative.
- A container's items move in one tick in one region. A double chest across a region border merges the regions, as other interactions do.
- A menu's items stay display only: they never enter an inventory, the cursor or a save.
- Duplication tests run with two players on one container.

## Shared and reused code

Reuses:

- The window and click code of the menus of the client events milestone: one window layer in `orewyn-edge` serves menus and real containers.
- The generated item and component codecs of `orewyn-protocol` (`schema/java/types/item.toml`, `components.toml`); the kernel gets a neutral stack type, not the packet type.
- The held item sync and item registry of the breaking and placing milestone, its behaviour library for container blocks, and the player data module of the movement milestone.
- `BlockEntity` in `orewyn-world` and the chunk conversion of `orewyn-anvil`, for container contents.
- The property test and replay setup of `orewyn-kernel` (`tests/replay.rs`), for random click sequences.

Builds for later:

- A neutral item stack crate or module with its NBT codec: item entities (the entities milestone), equipment (the combat milestone), trades (the villagers and raids milestone), loot (the loot and stations milestone).
- A container engine in which a container is a list of slots with rules, so a new screen is data plus a small file: trading (the villagers and raids milestone), the crafter (the pistons and minecarts milestone), enchanting, anvil, smithing and brewing (the loot and stations milestone).
- One item transfer function for every move between inventories, checked by the duplication property test: hoppers and droppers (the pistons and minecarts milestone) call it.
- A recipe engine over the vanilla data, with a coverage test for recipe types: smithing (the loot and stations milestone) and the recipe book (the advancements milestone).

## Testing

Integration tests assert what a client observes.

- Each click type gives the vanilla result in a table of cases. Random click sequences (property test) never create or destroy items.
- A test client crafts a table and smelts iron; contents survive a restart and open in vanilla.
- Two clients take the same stack in one tick: one gets it.
- A plugin cancels a click in a chest; the item stays and the client is resynced.
- With items in the inventory and a menu open, no click type (shift, number key, drag, drop) moves an item.

## Benchmarks

- `inventory-click` and `furnaces` (1 to 10,000 burning). Curves linear.

## Docs and decisions

- `docs/design/data-model.md` (item stacks), `docs/design/plugins.md`, `docs/design/cooper.md` in orewyn/cooper (schematic block entities with items), `docs/guides/plugins.md`, `docs/glossary.md` (item stack, data component, container).
- Skills: `orewyn-game-logic` (container events, and how they differ from menu events).
- `README.md`, `docs/README.md`, `docs/design/roadmap.md` (mark done when it is) and `cargo xtask docs`.
- An ADR for each decision.

## Acceptance criteria

- [ ] `cargo xtask check` passes.
- [ ] Clicks and recipes match vanilla on the test tables, and no sequence duplicates items.
- [ ] Inventories and containers round-trip with vanilla.
- [ ] Plugins hear and cancel clicks in real containers, and the menu tests of the client events milestone still pass.
- [ ] Docs, skills, ADRs and the glossary are updated as listed.

## How to work and report

1. ADRs: the stack type, the authority rule. 2. Stack model and codec. 3. Player inventory and clicks. 4. Containers and player data. 5. Crafting and furnaces. 6. Container events, and menus beside a real inventory.

Push each step to `main` as conventional commits; each commit passes `cargo xtask check`. Ask before you change the scope or the acceptance criteria. Report as in the overworld milestone.
