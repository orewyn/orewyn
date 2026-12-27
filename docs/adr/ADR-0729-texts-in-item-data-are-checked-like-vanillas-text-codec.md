# ADR-0729. Texts in item data are checked like vanilla's text codec

## Context

[ADR-0720](ADR-0720-item-values-are-checked-like-vanillas-save-codecs.md) left text components to their packet form, which takes any string, compound or list. A creative client, a command or a plugin could store a name such as `{nonsense:1}`, and a client disconnects on a text that it cannot decode. This replaces the last consequence of that record for text components.

## Decision

- A text component in an item is stored and sent only if vanilla's `ComponentSerialization.CODEC` reads it: what it says, its style, its events and the components inside it.
- It is checked in custom and item names, lore, pages of written books and the predicates that match them, sign lines, attribute displays, the texts of inline instruments, songs, trims and paintings, the custom name and sign lines of block entity data, and the custom name and text of entity data.
- The check is part of the table of limits of ADR-0720, so it acts in both directions: the whole component of the item is left out.
- The answers of vanilla's codec are recorded in `crates/orewyn-edge/tests/components/text.txt`, and a test holds the check to each.

## Consequences

- A new kind of text, click action or hover action in a game version is refused until it has a row.
- One bad line leaves out the whole lore, book or block entity data that holds it.
- A dialog that is written out in a click event is checked for its type and title only.
- A selector is read by a reader of its own, as strict as vanilla's; the command parser is not used for it.
- NBT paths are checked by orewyn's path reader, which may differ from vanilla's in rare spellings.
- Texts in entity and block entity data other than the fields above are still not checked.
