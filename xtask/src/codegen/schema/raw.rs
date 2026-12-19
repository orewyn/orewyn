//! The TOML shapes of the schema files.

use serde::Deserialize;

use super::Versions;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawField {
    pub name: String,
    #[serde(rename = "type")]
    pub ty: String,
    #[serde(default)]
    pub doc: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawTypes {
    #[serde(default, rename = "struct")]
    pub structs: Vec<RawStruct>,
    #[serde(default, rename = "enum")]
    pub enums: Vec<RawEnum>,
    #[serde(default, rename = "union")]
    pub unions: Vec<RawUnion>,
    #[serde(default, rename = "registry_id")]
    pub registry_ids: Vec<RawRegistryId>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawStruct {
    pub name: String,
    pub versions: Versions,
    #[serde(default)]
    pub doc: Option<String>,
    #[serde(default)]
    pub fields: Vec<RawField>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawEnum {
    pub name: String,
    pub versions: Versions,
    pub repr: String,
    #[serde(default)]
    pub doc: Option<String>,
    pub values: Vec<RawEnumValue>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawEnumValue {
    pub name: String,
    pub value: i64,
    #[serde(default)]
    pub doc: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawUnion {
    pub name: String,
    pub versions: Versions,
    pub tag: String,
    #[serde(default)]
    pub doc: Option<String>,
    pub variants: Vec<RawVariant>,
    #[serde(default)]
    pub fallback: Option<RawFallback>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawVariant {
    pub name: String,
    pub id: i64,
    #[serde(default)]
    pub doc: Option<String>,
    #[serde(default)]
    pub fields: Vec<RawField>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawFallback {
    pub name: String,
    pub tag_field: String,
    #[serde(default)]
    pub doc: Option<String>,
    #[serde(default)]
    pub fields: Vec<RawField>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawRegistryId {
    pub name: String,
    pub versions: Versions,
    pub registry: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawStateFile {
    pub state: String,
    /// The state lists only some of its packets so far.
    #[serde(default)]
    pub incomplete: bool,
    #[serde(default, rename = "packet")]
    pub packets: Vec<RawPacket>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RawPacket {
    pub name: String,
    pub direction: String,
    pub id: i32,
    pub versions: Versions,
    #[serde(default)]
    pub doc: Option<String>,
    #[serde(default)]
    pub fields: Vec<RawField>,
}
