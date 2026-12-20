//! Primitive types: their names, Rust types and strategies.

/// Primitive types.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Prim {
    Bool,
    I8,
    U8,
    I16,
    U16,
    I32,
    I64,
    F32,
    F64,
    VarInt,
    VarLong,
    Uuid,
    Position,
    Angle,
    BitSet,
    Identifier,
    Nbt,
    NbtCompound,
    OptionalNbt,
    Text,
    LpVec3,
    MoveDelta,
}

impl Prim {
    pub(super) fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "bool" => Self::Bool,
            "i8" | "byte" => Self::I8,
            "u8" | "ubyte" => Self::U8,
            "i16" | "short" => Self::I16,
            "u16" | "ushort" => Self::U16,
            "i32" | "int" => Self::I32,
            "i64" | "long" => Self::I64,
            "f32" | "float" => Self::F32,
            "f64" | "double" => Self::F64,
            "varint" => Self::VarInt,
            "varlong" => Self::VarLong,
            "uuid" => Self::Uuid,
            "position" => Self::Position,
            "angle" => Self::Angle,
            "bitset" => Self::BitSet,
            "identifier" => Self::Identifier,
            "nbt" => Self::Nbt,
            "nbt_compound" => Self::NbtCompound,
            "optional_nbt" => Self::OptionalNbt,
            "text" => Self::Text,
            "lp_vec3" => Self::LpVec3,
            "move_delta" => Self::MoveDelta,
            _ => return None,
        })
    }

    pub const fn rust(self) -> &'static str {
        match self {
            Self::Bool => "bool",
            Self::I8 => "i8",
            Self::U8 => "u8",
            Self::I16 => "i16",
            Self::U16 => "u16",
            Self::I32 => "i32",
            Self::I64 => "i64",
            Self::F32 => "f32",
            Self::F64 => "f64",
            Self::VarInt => "VarInt",
            Self::VarLong => "VarLong",
            Self::Uuid => "Uuid",
            Self::Position => "Position",
            Self::Angle => "Angle",
            Self::BitSet => "BitSet",
            Self::Identifier => "Identifier",
            Self::Nbt => "Nbt",
            Self::NbtCompound => "NbtCompound",
            Self::OptionalNbt => "OptionalNbt",
            Self::Text => "TextComponent",
            Self::LpVec3 => "LpVec3",
            Self::MoveDelta => "MoveDelta",
        }
    }

    pub const fn strategy(self) -> &'static str {
        match self {
            Self::Bool => "any::<bool>()",
            Self::I8 => "any::<i8>()",
            Self::U8 => "any::<u8>()",
            Self::I16 => "any::<i16>()",
            Self::U16 => "any::<u16>()",
            Self::I32 => "any::<i32>()",
            Self::I64 => "any::<i64>()",
            Self::F32 => "arb::f32_any()",
            Self::F64 => "arb::f64_any()",
            Self::VarInt => "arb::varint()",
            Self::VarLong => "arb::varlong()",
            Self::Uuid => "arb::uuid()",
            Self::Position => "arb::position()",
            Self::Angle => "arb::angle()",
            Self::BitSet => "arb::bitset()",
            Self::Identifier => "arb::identifier()",
            Self::Nbt => "arb::nbt()",
            Self::NbtCompound => "arb::nbt_compound()",
            Self::OptionalNbt => "arb::optional_nbt()",
            Self::Text => "arb::text_component()",
            Self::LpVec3 => "arb::lp_vec3()",
            Self::MoveDelta => "arb::move_delta()",
        }
    }
}
