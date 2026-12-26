# ADR-0428. Template placement places the armour stands of templates

## Context

Structure templates hold armour stands in their `entities`.

## Decision

- `extract-data` writes the data of a template entity as typed JSON, as for blocks, so that a saved stand keeps the tag types of vanilla's.
- Template placement keeps the armour stands, moves and turns them as `StructureTemplate.placeEntities` does, and adds them to the structure entity list ([ADR-0264](ADR-0264-one-list-of-structure-entities.md)).
- Each stand's NBT goes to the Anvil reader of placed entities, so a stand from a template and a loaded one are the same thing. All of the template's NBT is saved.

## Consequences

- A stand from a template keeps the old keys of the template (`ArmorItems`, `HandItems`, `Dimension`), which vanilla drops when it saves the entity.
