//! The root `generated/mod.rs`: constants, the packet table and the prelude.

use std::fmt::Write as _;

use super::{HEADER, camel};
use crate::codegen::schema::Schema;

pub(super) fn mod_file(
    schema: &Schema,
    protocol: u32,
    version_name: &str,
    states: &[&str],
) -> String {
    let mut out = String::from(HEADER);
    out.push_str("//! Packet codecs generated from `schema/java/`.\n\n");
    for s in states {
        let _ = writeln!(out, "pub mod {s};");
    }
    out.push_str("pub mod types;\n\n");
    let _ = writeln!(
        out,
        "/// The protocol version these codecs speak.\npub const PROTOCOL_VERSION: i32 = {protocol};\n"
    );
    let _ = writeln!(
        out,
        "/// The game version these codecs speak.\npub const VERSION_NAME: &str = \"{version_name}\";\n"
    );
    out.push_str("/// Every packet: state, direction, ID and vanilla name, sorted.\npub static PACKETS: &[crate::protocol::PacketInfo] = &[\n");
    for p in &schema.packets {
        let _ = writeln!(
            out,
            "crate::protocol::PacketInfo {{ state: crate::protocol::State::{}, direction: crate::protocol::Direction::{}, id: {:#04x}, name: \"{}\" }},",
            camel(&p.state),
            camel(&p.direction),
            p.id,
            p.name
        );
    }
    out.push_str("];\n\n");
    out.push_str(&prelude());
    out
}

/// The protocol crate's names that every generated module imports. A
/// schema type must not take one of them.
pub const PRELUDE_NAMES: &[&str] = &[
    "Angle",
    "BitSet",
    "BoundedString",
    "Chained",
    "Decode",
    "DecodeError",
    "DecodeErrorKind",
    "DecodeResult",
    "Delimited",
    "Direction",
    "Either",
    "Encode",
    "FixedBitSet",
    "IdOr",
    "IdSet",
    "Identifier",
    "JsonText",
    "LengthPrefixed",
    "LpVec3",
    "Masked",
    "MaskedVec",
    "MoveDelta",
    "Nbt",
    "NbtCompound",
    "OptionalNbt",
    "Packet",
    "Patch",
    "Position",
    "PrefixedBytes",
    "PrefixedVec",
    "RestBytes",
    "State",
    "TaggedUnion",
    "Terminated",
    "TextComponent",
    "Uuid",
    "VarInt",
    "VarLong",
    "decode_exact",
    "marker",
];

fn prelude() -> String {
    let allow =
        "#[allow(unused_imports, reason = \"each generated module uses a different part\")]";
    format!(
        "/// Everything generated code refers to.
pub(crate) mod prelude {{
    {allow}
    pub use super::types::*;
    {allow}
    pub use crate::protocol::{{{}}};
    #[cfg(feature = \"proptest\")]
    {allow}
    pub use crate::protocol::arbitrary as arb;
    #[cfg(feature = \"proptest\")]
    {allow}
    pub use proptest::prelude::*;
}}
",
        PRELUDE_NAMES.join(", ")
    )
}
