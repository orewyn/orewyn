# ADR-0719. Item values are checked like vanilla's save codecs

## Context

[ADR-0710](ADR-0710-components-without-a-packet-codec-are-sent-as-saved.md) checked only the shape of a value. A value of the right shape can still be one that vanilla cannot read, such as a tag that does not exist or a dispense behaviour without its fields, and a client disconnects when it is shown the item. The vanilla server also refuses numbers outside their ranges from a creative client. This replaces the check that ADR-0710 describes.

## Decision

- A component is stored and sent only if it keeps to the limits of vanilla's save codec for it: ranges of numbers, tags that clients are told, properties that a block has, the fields of dispense behaviours and consume effects, and every item predicate of `lock`, `can_break` and `can_place_on`.
- The limits are one table in `edge/components/limits/`, applied to the saved form in both directions, so it covers a creative client, a command, a plugin and loaded data.
- A component that breaks a limit is left out. The rest of the stack stays.

## Consequences

- A predicate type, behaviour type or field that a new game version adds with limits needs a row. Until then an unknown predicate type is refused, and a new limit is not checked.
- A tag or registry entry that only a data pack of another instance has is left out.
- The rules about a whole stack, such as a damageable item that also stacks, are not checked: a client reads such a stack.
- Text components and saved entity and block entity data are checked by their packet forms only.
