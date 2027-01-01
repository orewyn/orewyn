# ADR-3527. Every packet with text names the event that checks it

## Context

The events that let a plugin check typed text were added one by one, and the names typed at anvils and the texts of creative items were missed.

## Decision

- `schema/java/typed-text.toml` lists every serverbound packet of the configuration and play states that can carry a string, a text, bytes, NBT or an item.
- Each entry names an event of `orewyn:player`, or says why the packet needs none.
- `cargo xtask check` fails on a packet that the list lacks, on an entry that fits no such packet, and on a name that is no event. It reads the types of the schema, so a text inside a shared type counts.
- A type with `Item` in its name counts, also where the schema keeps only hashes of the item's texts.

## Consequences

- A new packet with text cannot be added without a decision about who checks it.
- The check cannot tell whether a reason is true, or whether a named event can refuse the text. A reviewer does.
- The handshake, status and login states are not covered: a player types nothing there in the game.
- A new field in a packet that is listed already passes.
