# ADR-0728. The provider of a world's mobs gives the rules of their bodies

## Context

A plugin that runs the mobs of a world ([ADR-0593](ADR-0593-a-plugin-runs-the-mobs-of-a-world.md)) chose what they do, but the core still decided how they breed, are tamed and sheared, what grass gives them and what they lay. Those rules must be able to leave the core with the vanilla mobs.

## Decision

- Each `MobType` carries `MobRules`: `breeding`, `taming`, `shearing`, `grazing` and `laying`. It replaces `tamed_by`. A rule that is absent means that the type does not do it.
- In a world whose mobs are a plugin's, those are the only rules, also for a type that the plugin does not list. Other worlds keep the rules of vanilla, in one place (`kernel/entities/rules.rs`).
- The rules are data, asked once at load with the types. No click and no bite calls the plugin.
- What a mob gives to shears or lays is the roll of a loot table that the rule names, on the mob with its variant, colour and shorn mark. Vanilla's rules name vanilla's tables, so a data pack changes them.
- The core keeps the body: who is ready, the age and love, the owner, the shorn mark, the block that grass leaves and what a baby takes from its parents.

## Consequences

- A provider that relied on the core for one of these must now give the rule, and must be built again.
- A rule cannot depend on more than the loot table's conditions on the mob. A provider cannot choose what a baby looks like, or what is food for grazing beyond the plant and the grass block of vanilla.
- Only a sheep, a snow golem and a bogged show that they are shorn, so a shearing rule of another type gives each time.
- Brushing an armadillo stays a rule of the core.
- Security: a rule comes from the provider, so the instance does not start with one out of bounds (`MobRules::is_valid`). A rule reaches no packet, file or listener. A table that does not exist drops nothing, a type that does not exist in `becomes` changes nothing, and grazing takes only what vanilla's sheep take, under `mob_griefing`.
