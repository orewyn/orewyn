//! The status ping: what the server list shows.

use super::decl::{NUMBER, TEXT, event, set_ops, value};
use alloc::string::String;
use alloc::vec::Vec;

use super::decisions::{FieldDef, decide_fn};
use super::{Decisions, Modifier, Value};
use crate::Uuid;
use crate::text::Text;

/// A line of the hover list.
#[derive(Debug, Clone, PartialEq, Eq)]
// twin type: the SDK's `Uuid` and the instance's are different types
pub struct SampleEntry {
    /// The text of the line.
    pub name: String,
    /// A UUID. The client shows no UUID for a plain line.
    pub uuid: Uuid,
}

impl SampleEntry {
    /// A line of text with the nil UUID.
    #[must_use]
    pub fn line(text: impl Into<String>) -> Self {
        Self {
            name: text.into(),
            uuid: Uuid::default(),
        }
    }
}

/// A whole server list entry.
#[derive(Debug, Clone, PartialEq)]
// twin type: the SDK's `Text` and the instance's are different types, as are the `SampleEntry`s
pub struct StatusView {
    /// The description.
    pub motd: Text,
    /// The version text.
    pub version_name: String,
    /// The protocol number.
    pub protocol: i32,
    /// The online count.
    pub online: u32,
    /// The max count.
    pub max: u32,
    /// The hover list.
    pub sample: Vec<SampleEntry>,
    /// The icon, a 64 by 64 PNG.
    pub favicon: Option<Vec<u8>>,
}

/// A server list request: `orewyn:status/ping`.
#[derive(Debug, Clone, PartialEq)]
pub struct StatusPing {
    /// The protocol of the client.
    pub client_protocol: i32,
    /// The host name that the client typed.
    pub host: String,
    /// The port that the client typed.
    pub port: u16,
    /// The client's address.
    pub remote_ip: String,
    /// Players online.
    pub online: u32,
    /// What the entry shows before any plugin decides.
    pub defaults: StatusView,
}

/// The fields of `orewyn:status/ping`.
pub const PING_FIELDS: &[FieldDef] = &[
    value("motd", TEXT),
    value("version-name", TEXT),
    value("protocol", TEXT),
    value("online", NUMBER),
    value("max", NUMBER),
    set_ops("sample"),
    value("favicon", TEXT),
];

event! {
    StatusPing => "orewyn:status/ping";
}

impl Decisions<StatusPing> {
    decide_fn!(
        /// Sets the description.
        set_motd, PING_FIELDS, "motd", into Set(impl Into<Text>) => Value::Text);
    decide_fn!(
        /// Sets the description at override rank.
        override_motd, PING_FIELDS, "motd", into Override(impl Into<Text>) => Value::Text);
    decide_fn!(
        /// Sets the version text.
        set_version_name, PING_FIELDS, "version-name", into Set(impl Into<String>) => Value::Str);
    decide_fn!(
        /// Sets the version text at override rank.
        override_version_name, PING_FIELDS, "version-name", into Override(impl Into<String>) => Value::Str);
    decide_fn!(
        /// Sets the protocol number.
        set_protocol, PING_FIELDS, "protocol", value Set(i32) => |v| Value::Int(i64::from(v)));
    decide_fn!(
        /// Sets the protocol number at override rank.
        override_protocol, PING_FIELDS, "protocol", value Override(i32) => |v| Value::Int(i64::from(v)));
    decide_fn!(
        /// Sets the online count.
        set_online, PING_FIELDS, "online", value Set(u32) => |v| Value::Int(i64::from(v)));
    decide_fn!(
        /// Sets the online count at override rank.
        override_online, PING_FIELDS, "online", value Override(u32) => |v| Value::Int(i64::from(v)));
    decide_fn!(
        /// Changes the online count.
        modify_online, PING_FIELDS, "online", Modify(Modifier));
    decide_fn!(
        /// Sets the max count.
        set_max, PING_FIELDS, "max", value Set(u32) => |v| Value::Int(i64::from(v)));
    decide_fn!(
        /// Sets the max count at override rank.
        override_max, PING_FIELDS, "max", value Override(u32) => |v| Value::Int(i64::from(v)));
    decide_fn!(
        /// Changes the max count.
        modify_max, PING_FIELDS, "max", Modify(Modifier));
    decide_fn!(
        /// Adds a line to the hover list.
        add_sample, PING_FIELDS, "sample", value Add(SampleEntry) => Value::Entry);
    decide_fn!(
        /// Removes a line from the hover list.
        remove_sample, PING_FIELDS, "sample", value Remove(SampleEntry) => Value::Entry);
    decide_fn!(
        /// Sets the icon.
        set_favicon, PING_FIELDS, "favicon", value Set(Vec<u8>) => Value::Bytes);
    decide_fn!(
        /// Sets the icon at override rank.
        override_favicon, PING_FIELDS, "favicon", value Override(Vec<u8>) => Value::Bytes);
}
