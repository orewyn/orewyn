//! The schema model, read from `schema/java/*.toml`.

mod load;
mod raw;

use super::ty::Ty;
pub use load::{STATES, load};
pub use raw::RawEnumValue;

/// A protocol version range, inclusive.
pub type Versions = [u32; 2];

#[derive(Debug, Clone)]
pub struct Field {
    pub name: String,
    pub ty: Ty,
    pub doc: Option<String>,
}

/// A shared type.
#[derive(Debug)]
pub enum TypeDef {
    Struct {
        name: String,
        doc: Option<String>,
        fields: Vec<Field>,
    },
    Enum {
        name: String,
        doc: Option<String>,
        repr: Ty,
        values: Vec<RawEnumValue>,
    },
    Union {
        name: String,
        doc: Option<String>,
        tag: Ty,
        variants: Vec<Variant>,
        fallback: Option<Fallback>,
    },
    RegistryId {
        name: String,
        registry: String,
    },
}

impl TypeDef {
    pub fn name(&self) -> &str {
        match self {
            Self::Struct { name, .. }
            | Self::Enum { name, .. }
            | Self::Union { name, .. }
            | Self::RegistryId { name, .. } => name,
        }
    }
}

#[derive(Debug)]
pub struct Variant {
    pub name: String,
    pub id: i64,
    pub doc: Option<String>,
    pub fields: Vec<Field>,
}

#[derive(Debug)]
pub struct Fallback {
    pub name: String,
    pub tag_field: String,
    pub doc: Option<String>,
    pub fields: Vec<Field>,
}

#[derive(Debug)]
pub struct Packet {
    /// Vanilla name, such as `minecraft:intention`.
    pub name: String,
    pub state: String,
    /// `clientbound` or `serverbound`.
    pub direction: String,
    pub id: i32,
    pub doc: Option<String>,
    pub fields: Vec<Field>,
}

pub struct Schema {
    pub types: Vec<TypeDef>,
    pub packets: Vec<Packet>,
    /// States whose files say `incomplete = true`.
    pub incomplete: Vec<String>,
}
