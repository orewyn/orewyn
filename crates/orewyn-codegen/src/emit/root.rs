//! The root `generated/mod.rs`: constants, the packet table and the prelude.

use std::fmt::Write as _;

use super::{HEADER, camel};
use crate::schema::Schema;

pub(super) fn mod_file(schema: &Schema, states: &[&str]) -> String {
    let mut out = String::from(HEADER);
    out.push_str("");
    for s in states {
        let _ = writeln!(out, "pub mod {s};");
    }
    out.push_str("pub mod types;\n\n");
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

/// What `version.toml` states about the release.
#[allow(missing_docs, reason = "the fields are the keys of version.toml")]
pub struct Release<'a> {
    pub protocol: u32,
    pub name: &'a str,
    pub data_version: i32,
    pub data_packs: [u32; 2],
    pub resource_packs: [u32; 2],
    pub series: &'a str,
    pub build_time: &'a str,
}

/// The version file: the constants that code outside the Java protocol needs too, so
/// they stay out of `protocol/generated`, which a game build does not compile.
pub fn version_file(release: &Release) -> String {
    let Release {
        protocol,
        name,
        data_version,
        data_packs: [major, minor],
        resource_packs: [resource_major, resource_minor],
        series,
        build_time,
    } = release;
    format!(
        "{HEADER}/// The protocol version the codecs speak.\npub const PROTOCOL_VERSION: i32 = {protocol};\n\n\
         /// The game version of the codecs and the vanilla data.\n\
         pub const VERSION_NAME: &str = \"{name}\";\n\n\
         /// The `DataVersion` of the world files of the game version.\n\
         pub const DATA_VERSION: i32 = {data_version};\n\n\
         /// The major and minor data pack format of that version.\n\
         pub const DATA_PACK_FORMAT: (u32, u32) = ({major}, {minor});\n\n\
         /// The major and minor resource pack format of that version.\n\
         pub const RESOURCE_PACK_FORMAT: (u32, u32) = ({resource_major}, {resource_minor});\n\n\
         /// The series of the `DataVersion`.\n\
         pub const VERSION_SERIES: &str = \"{series}\";\n\n\
         /// When Mojang built the release.\n\
         pub const BUILD_TIME: &str = \"{build_time}\";\n"
    )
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
