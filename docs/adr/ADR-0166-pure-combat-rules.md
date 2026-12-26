# ADR-0166. Combat rules are a pure kernel module with stages as inputs

## Context

Players and mobs need vanilla damage, health, hunger and effects, with damage stages that plugin events can change.

## Decision

- The rules are `orewyn::kernel::combat`: plain state (`Living`, `FoodData`, `Experience`) and functions on it. No player, packet or event code. Randomness is an argument.
- A hit has two steps. `Living::prepare` decides whether it happens and changes nothing. `Living::apply` changes health, absorption and invulnerability. A cancelled event drops the `PendingHit`.
- Between them, `DamageStages` holds the inputs of the reductions (armour, toughness, armour effectiveness, resistance level, protection points, absorption), not the amounts each removed. An event changes an input and `resolve` redoes the arithmetic in vanilla's order.
- Damage types, their tags and the enchantment values are read from `data/vanilla` at start. Weapon, armour, food and effect numbers are not in the data reports, so they are tables copied from the vanilla classes.
- Effect ticks return actions (heal, damage, exhaust, feed). The caller applies each one, so effect damage passes the same event as any other.
- The combat test table is a public module, `combat::harness`.
- Melee fights are recorded from vanilla (`cargo xtask combat-record`); the rules must give the same health and absorption after each hit, bit for bit. A stage that vanilla skips is skipped.

## Consequences

The copied tables must be checked by hand on a version update.
