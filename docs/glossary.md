# Glossary

- **Clientbound**: sent from the server to the client.
- **Serverbound**: sent from the client to the server.
- **State**: a protocol phase: handshake, status, login, configuration or play. Packet IDs are only unique within one state and direction.
- **Edge**: the part of Loam that speaks one client protocol and turns it into neutral types. In 0.0.1 only the Java edge exists.
- **Neutral type**: a type that does not depend on one protocol variant, such as a player profile.
- **Protocol version**: the number a client sends in the handshake. Java 26.4.1 uses 779.
- **Schema**: the TOML files in `schema/java/` that describe every packet.
- **Codegen**: `cargo xtask codegen`, which turns the schema into Rust code.
- **VarInt, VarLong**: variable-length integers, 7 bits per byte, low bits first.
- **Network NBT**: NBT whose root tag has no name.
- **Known packs**: data packs that both sides already have. Registry entries from a known pack are sent without data.
- **Offline mode**: login without a Mojang session check. For development only.
- **Online mode**: login with encryption and a Mojang session check.
- **Void world**: a world with no chunks.
- **Vanilla**: the official game by Mojang.
