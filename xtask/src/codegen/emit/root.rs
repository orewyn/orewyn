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
    out.push_str("/// Every packet: state, direction, ID and vanilla name, sorted.\npub static PACKETS: &[crate::PacketInfo] = &[\n");
    for p in &schema.packets {
        let _ = writeln!(
            out,
            "crate::PacketInfo {{ state: crate::State::{}, direction: crate::Direction::{}, id: {:#04x}, name: \"{}\" }},",
            camel(&p.state),
            camel(&p.direction),
            p.id,
            p.name
        );
    }
    out.push_str("];\n\n");
    out.push_str(PRELUDE);
    out
}

const PRELUDE: &str = "/// Everything generated code refers to.
pub(crate) mod prelude {
    #[allow(unused_imports, reason = \"each generated module uses a different part\")]
    pub use super::types::*;
    #[allow(unused_imports, reason = \"each generated module uses a different part\")]
    pub use crate::{
        Angle, BitSet, BoundedString, Decode, DecodeError, DecodeErrorKind, DecodeResult, Delimited, Direction, Either, Encode,
        FixedBitSet, IdOr, IdSet, Identifier, JsonText, LengthPrefixed, Nbt, NbtCompound, OptionalNbt, Packet, Patch,
        Position, PrefixedBytes, PrefixedVec, RestBytes, State, TaggedUnion, TextComponent, Uuid, VarInt, VarLong,
        decode_exact, marker,
    };
    #[cfg(feature = \"proptest\")]
    #[allow(unused_imports, reason = \"each generated module uses a different part\")]
    pub use crate::arbitrary as arb;
    #[cfg(feature = \"proptest\")]
    #[allow(unused_imports, reason = \"each generated module uses a different part\")]
    pub use proptest::prelude::*;
}
";
