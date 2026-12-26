# 0220. Combat rules are a pure kernel module with stages as inputs

Status: accepted

## Context

The [combat milestone](../milestones/combat.md) needs vanilla damage, health, hunger and effects for players, and from the mob AI milestone for mobs. It asks for damage stages that plugin events can change, and for numbers from the vanilla data where it has them. The player thread of the movement milestone is not landed, so nothing can be wired yet.

## Decision

- The rules are `orewyn::kernel::combat`: plain state (`Living`, `FoodData`, `Experience`) and functions on it. No player, packet or event code. Randomness is an argument.
- A hit has two steps. `Living::prepare` decides whether it happens and changes nothing. `Living::apply` changes health, absorption and invulnerability. A cancelled event drops the `PendingHit`.
- Between them, `DamageStages` holds the inputs of the reductions (armour, toughness, armour effectiveness, resistance level, protection points, absorption), not the amounts each one removed. An event changes an input and `resolve` redoes the arithmetic in vanilla's order, so a change to an early stage reaches the later ones.
- Damage types, their tags and the enchantment values are read from `data/vanilla` when the server starts. Weapon, armour, food and effect numbers are not in the data reports, so they are tables in the source that match vanilla.
- Effect ticks return actions (heal, damage, exhaust, feed). The caller applies each one, so effect damage passes the same event as any other.
- The combat test table is a public module, `combat::harness`, so mob and enchantment milestones add rows.
- Melee fights in `tests/vanilla/combat` are recorded from vanilla (`cargo xtask combat-record`); the rules must give the same health and absorption after each hit, bit for bit. A stage that vanilla skips is skipped, because an identity in real numbers is not one in floats.

## Consequences

- Combat is testable without a server, and mobs use it unchanged.
- The `vanilla:combat` extension and the events are still to be written on top. A damage contract declares the stage fields with the value merge rule.
- The copied tables must be checked by hand on a version update. Item components and attribute modifiers would replace them when items carry them.
