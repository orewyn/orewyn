# Packet schema

`schema/java/` describes every packet of the Java Edition release that Loam targets. It is the single source of truth for packets ([ADR 0004](../docs/adr/0004-schema-is-source-of-truth.md)). `cargo xtask codegen` turns it into `crates/loam-protocol/src/generated/`, one Rust file per packet and per shared type.

## Why TOML

- **Readable**: a packet is a short table of named, typed fields.
- **Diff-friendly**: one field per line, no closing-bracket noise, stable key order.
- **No new dependency**: the config file already uses the `toml` crate.
- KDL was the alternative. It reads well for nested data, but needs another parser, and its Rust ecosystem is smaller. JSON has no comments. YAML has surprising implicit types.

## Files

| File | Contents |
|---|---|
| `version.toml` | The target release name and protocol version |
| `types.toml` | Shared types: enums, structs, tagged unions, registry IDs |
| `registries.toml` | The registries sent in the configuration state, in order |
| `types/*.toml` | More shared types, one file per topic, read in name order after `types.toml` |
| `<state>.toml` | The packets of one state: handshake, status, login, configuration, play |

A state file may set `incomplete = true` at the top. The generator then accepts that the file lists only some of the state's packets, and reports the ones left out. The play state is incomplete until the rest of its packets are written ([ADR 0020](../docs/adr/0020-join-as-spectator-in-the-void.md)).

Every entry has `versions = [from, to]`, an inclusive protocol version range. The generator keeps only entries whose range holds the target version.

## A packet

```toml
[[packet]]
name = "minecraft:intention"   # the vanilla name, as in the packets report
direction = "serverbound"      # or "clientbound"
id = 0x00
versions = [779, 779]
doc = "The first packet of every connection."
fields = [
  { name = "protocol_version", type = "varint" },
  { name = "host_name", type = "string(1024)" },
]
```

## Types

| Type | Wire form |
|---|---|
| `bool`, `i8`, `u8`, `i16`, `u16`, `i32`, `i64`, `f32`, `f64` | Big-endian |
| `varint`, `varlong` | Variable length, 7 bits per byte |
| `string(N)` | VarInt byte length, UTF-8, at most N UTF-16 units |
| `json(N)` | A `string(N)` that holds JSON |
| `identifier`, `uuid`, `position`, `angle` | As vanilla |
| `bitset`, `fixed_bitset(BITS)` | VarInt count of longs; or BITS/8 bytes |
| `nbt`, `nbt_compound`, `optional_nbt` | Network NBT (nameless root); `optional_nbt` may be an end tag |
| `text` | A text component as network NBT |
| `bytes(N)`, `rest(N)` | VarInt-prefixed bytes; the rest of the packet |
| `option(T)` | Boolean, then T if true |
| `array(T)`, `array(T, N)` | VarInt count, then T items (default limit 1,048,576) |
| `fixed(T, N)` | Exactly N items |
| `id_or(T)` | VarInt: 0 then inline T, or registry ID + 1 |
| `or(A, B)` | Boolean: true then A, false then B |
| `id_set` | VarInt: 0 then a tag name, or count + 1 then IDs |
| `patch(A, R)` | Count of A, count of R, the A items, the R items |
| `delimited(U)` | A union's tag, then its body with a VarInt byte length |
| `length_prefixed(T, N)` | T inside a VarInt byte length of at most N |
| `box(T)` | T on the heap, to break type cycles |
| `flags` | One byte of presence bits for the `flag` and `if_flag` fields after it; computed when encoding, so it has no Rust field |
| `flag(MASK)` | A boolean kept in bits of the last `flags` byte; nothing on the wire of its own |
| `if_flag(T, MASK)` | T, present when the bits of the last `flags` byte are set |
| `CamelName` | A shared type from `types.toml` |

Shared types live in `types.toml` and in the files of `types/`, which are read in name order as if they were one file:

- `[[enum]]`: named values with a `repr` (such as `varint`).
- `[[struct]]`: fields in order.
- `[[union]]`: a `tag` type, then the fields of the variant with that tag `id`. An optional `fallback` variant takes any other tag and keeps it in `tag_field`.
- `[[registry_id]]`: a VarInt ID into one registry, as its own Rust type.

## Sources

Packet names and IDs come from the vanilla packets report (`cargo xtask extract-data`). Field layouts were read from the stream codecs of the 26.4.1 game, and cross-checked with the protocol pages on minecraft.wiki. When the report is present, `cargo xtask codegen` fails if a packet is missing or has a different ID.

The schema is Loam's own description of the wire format. It holds facts about the protocol (names, IDs, field order and types), not Mojang's code or data files ([ADR 0015](../docs/adr/0015-schema-is-original-work.md)).
