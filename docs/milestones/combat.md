# Milestone: combat

This is the prompt for the combat milestone. It follows the roadmap entry "Combat: damage stages, health, hunger, death, respawn. Attack and interact entity events". A pruning knife cuts the plant so that it grows back: players take damage, die and return.

Status: planned on 2026-12-21. Melee between players is built ([#196](https://github.com/orewyn/orewyn/issues/196), [ADR i0196](../adr/i0196-melee-damage-is-a-kernel-pipeline-with-stage-events.md)): combat is a kernel step, not a `vanilla:combat` extension, as that ADR explains. Environment damage is built ([#197](https://github.com/orewyn/orewyn/issues/197), [ADR i0197](../adr/i0197-environment-damage-reads-the-blocks-around-a-player.md)). Magma, campfires, berry bushes and falling stalactites followed, and fire, air and cold are saved with the player ([#631](https://github.com/orewyn/orewyn/issues/631)). Death and respawn are built ([#200](https://github.com/orewyn/orewyn/issues/200), [ADR i0200](../adr/i0200-death-and-respawn.md)). Thrown snowballs, eggs and ender pearls are built ([#642](https://github.com/orewyn/orewyn/issues/642), [ADR i0642](../adr/i0642-projectiles-fly-in-the-kernel.md)), arrows from bows ([#643](https://github.com/orewyn/orewyn/issues/643)) and from crossbows ([#675](https://github.com/orewyn/orewyn/issues/675)), thrown tridents ([#644](https://github.com/orewyn/orewyn/issues/644)) and splash and lingering potions ([#645](https://github.com/orewyn/orewyn/issues/645), [ADR i0645](../adr/i0645-thrown-potions-burst-in-the-kernel.md)). Bottles o' enchanting fly and break into experience ([#975](https://github.com/orewyn/orewyn/issues/975)). Wind charges and firework rockets are built ([#646](https://github.com/orewyn/orewyn/issues/646), [ADR i0646](../adr/i0646-wind-bursts-and-rockets.md)). Hunger, eating, natural healing and the world difficulty are built ([#198](https://github.com/orewyn/orewyn/issues/198), [ADR i0198](../adr/i0198-hunger-is-a-kernel-step.md)). Drinking potions is built ([#790](https://github.com/orewyn/orewyn/issues/790)). Status effects are built ([#199](https://github.com/orewyn/orewyn/issues/199), [ADR i0199](../adr/i0199-status-effects-are-synced-by-difference.md)): players only, given by `effect`, food and potions, with the effect change event ([#961](https://github.com/orewyn/orewyn/issues/961), [ADR i0961](../adr/i0961-effect-changes-wait-for-plugins.md)), without effects of mobs. Explosions and TNT are built ([#202](https://github.com/orewyn/orewyn/issues/202), [ADR i0202](../adr/i0202-explosions.md)), without the `explosions` benchmark and the limits that the ADR lists. Hits wear shields and armour, and health is saved with the player ([#578](https://github.com/orewyn/orewyn/issues/578), [ADR i0578](../adr/i0578-gear-wears-and-health-is-saved.md)), and so does the weapon that a player attacks with ([#885](https://github.com/orewyn/orewyn/issues/885), [ADR i0885](../adr/i0885-the-attacking-weapon-wears.md)). Plugins hear and cancel attacks on and uses of players and entities ([#959](https://github.com/orewyn/orewyn/issues/959), [ADR i0959](../adr/i0959-hit-and-use-events-name-any-entity.md)). Plugins decide death and respawn ([#960](https://github.com/orewyn/orewyn/issues/960), [ADR i0960](../adr/i0960-plugins-decide-death-and-respawn.md)). Plugins change and cancel the damage of a hit ([#203](https://github.com/orewyn/orewyn/issues/203)). The rest is not started. Written before the milestones under it were built: see [how to use a planned prompt](../design/roadmap.md#planned-prompts).

---

You are a senior Rust engineer. You build the combat milestone of orewyn, on top of the entities milestone. Read `AGENTS.md`, `docs/design/`, the skills in `skills/` and the earlier milestone prompts first. The rules, checks and principles of earlier milestones still apply. This prompt adds to them and does not repeat them.

Goal of this milestone: survival works against the world and other players with vanilla numbers: damage, armour, food, effects, death and respawn.

Project context:

- Events support named damage stages ([events](../design/events.md)). The player control milestone lists attack and interact events as needs of plugins that police players, and [client events](client-events.md) leaves only those two to this milestone.

## Can start

- After the entities milestone. Damage from fire, lava and falling blocks needs the fluids and portals milestone.

## Scope

In scope:

- Health, absorption, invulnerability ticks, knockback, attack cooldown, criticals, sweeping, shields.
- Damage stages as event fields: armour, enchantments, resistance, absorption. Each damage source of the registry.
- Environment damage: fall, fire, lava, drowning, suffocation, cactus, falling blocks, void, freezing.
- Hunger, saturation, food and drink, natural healing. World difficulty as a world setting; the rest of the game rules come with the weather and sleep milestone.
- Status effects, their ticks and particles, and their effect on movement, which the movement milestone left to this one.
- Death: messages, drops, experience, the respawn screen, spawn points from the world, keep-inventory.
- Projectiles: arrows, tridents, snowballs, eggs, ender pearls, thrown potions, wind charges and fireworks.
- Explosions and TNT.
- Events: attack, interact with entity, damage, death, respawn, effect change. Attack and interact also reach the armour stands, item frames and interaction entities of the entities milestone.

Out of scope:

- Enchantment effects beyond the values combat reads (the enchanting itself comes with the loot and stations milestone). Beds and respawn anchors (weather and sleep). Old combat rules: a plugin can make them as Tier 3.

## Design and rules

- Combat is a `vanilla:combat` extension where the event pipeline allows, so an admin can replace it. An extension runs in the default world only unless it lists its worlds ([ADR 0036](../adr/0036-default-world-selection-for-extensions.md)), so the default config lists all worlds for it. The numbers come from the vanilla data where it has them.
- A hit is checked against the reach with vanilla's distance margin; it is not trusted. Vanilla does not rewind positions for latency, so Tier 1 does not either.
- Explosions change blocks in a random order, as vanilla does, through the block pipeline, so protection plugins can stop them.
- The reach of a hit and of an explosion in one tick is declared and tested against the region merge buffer ([ADR 0065](../adr/0065-region-merge-split-and-keys.md)).

## Shared and reused code

Reuse:

- The event pipeline (`orewyn-kernel` `events`, `pipeline`) with its merge rules and sidecar files: each damage stage is a field, with no second mechanism.
- The grid, tracking and item entities of the entities milestone; `vanilla:physics` (the movement milestone) for knockback and projectile movement; block batches and neighbour updates of the breaking and placing milestone.
- The client events of [client events](client-events.md): swing and use item exist, so only attack and interact with an entity are new.
- `orewyn-kernel` `client_ops` for setbacks, and particles from `host:display/write` (the plugin display milestone).

Build for later milestones:

- Health, damage and effects for any living entity, not only players: mobs from the mob AI milestone on use them unchanged.
- One projectile engine with a small definition for each projectile: skeletons (hostile mobs), fireballs and wither skulls (Nether mobs), shulker bullets and dragon fireballs (End mobs).
- One explosion service: creepers (hostile mobs), the Wither (Nether mobs), end crystals (End mobs), beds and anchors (weather and sleep).
- The fixed drop list as one data table with one lookup function, so the loot and stations milestone replaces a single place.
- A table-driven combat test harness (attacker, weapon, armour, effect, expected damage), reused by every mob milestone and by enchantments (the loot and stations milestone).

## Testing

Integration tests assert what a client observes.

- A table of hits (weapon, armour, effect) gives the vanilla damage.
- A player falls 10 blocks, starves on hard, dies to each source, drops items and respawns.
- TNT breaks the vanilla set of blocks for a seed.
- A plugin in the protection band cancels damage.

## Benchmarks

- `melee` and `explosions`. Curves linear in hits and in exploded blocks.

## Docs and decisions

- `docs/design/events.md` (damage stages), `docs/glossary.md` (damage stage, status effect).
- Skills: `orewyn-extension` (damage and death events).
- `README.md`, `docs/README.md`, `docs/design/roadmap.md` (mark done when it is) and `cargo xtask docs`.
- An ADR for each decision.

## Acceptance criteria

- [ ] `cargo xtask check` passes.
- [ ] Damage, hunger and effect cases match vanilla.
- [ ] PvP works between two vanilla clients.
- [ ] Attack and interact events reach plugins at instance, world and region scope.
- [ ] Docs, skills, ADRs and the glossary are updated as listed.

## How to work and report

1. ADRs: stages, reach checks. 2. Health and death. 3. Melee and armour. 4. Food and effects. 5. Projectiles and explosions.

Push each step to `main` as conventional commits; each commit passes `cargo xtask check`. Ask before you change the scope or the acceptance criteria. Report as in the overworld milestone.
