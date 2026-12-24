# i0882. Generation places the armour stands of templates

Status: accepted

## Context

Generation did not read the `entities` of structure templates. The only template entities of a type that orewyn has are the two armour stands of `village/taiga/houses/taiga_armorer_2` ([issue 882](https://github.com/orewyn/orewyn/issues/882)); the others are mobs.

## Decision

- `extract-data` writes the data of a template entity as typed JSON, as it does for blocks, so that a saved stand keeps the tag types of vanilla's. The extraction hash changes, so older data is refused ([ADR i0698](i0698-stale-vanilla-data-is-refused.md)).
- Template placement keeps the armour stands, moves and turns them as `StructureTemplate.placeEntities` does, and adds them to the structure entity list ([ADR i0193](i0193-one-list-of-structure-entities.md)) in the chunk whose bounds hold their block.
- The generator hands each stand's NBT to the Anvil reader of placed entities, so a generated stand and a loaded one are the same thing. All of the template's NBT is saved.
- Its UUID comes from its block, as that of a hung frame does.

## Consequences

A mob in a template appears only as the plugin mob that looks like it ([ADR i0209](i0209-plugin-mobs-of-structure-templates.md)). The UUID differs from vanilla's, which is random. A generated stand keeps the old keys of the template (`ArmorItems`, `HandItems`, `Dimension`), which vanilla drops when it saves the entity.
