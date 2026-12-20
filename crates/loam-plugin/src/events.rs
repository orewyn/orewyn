//! The events that plugins can subscribe to, and the host components.

use crate::manifest::Role;

/// One field of an event that plugins can set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FieldDef {
    /// The field name, as a manifest writes it.
    pub name: &'static str,
}

/// An event that the host raises.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EventDef {
    /// The event ID, `package:namespace/event`.
    pub id: &'static str,
    /// The roles that handle it. Proxy plugins will handle it in a cluster;
    /// on one instance with the edge inside, game plugins handle it too.
    pub roles: &'static [Role],
    /// The fields that plugins can set. The merge rule of each is Value.
    pub fields: &'static [FieldDef],
}

/// Every event of 0.0.2. The status ping is the first.
pub const EVENTS: &[EventDef] = &[EventDef {
    id: "loam:status/ping",
    roles: &[Role::Proxy, Role::Game],
    fields: &[
        FieldDef { name: "motd" },
        FieldDef {
            name: "version-name",
        },
        FieldDef { name: "protocol" },
        FieldDef { name: "online" },
        FieldDef { name: "max" },
        FieldDef { name: "sample" },
        FieldDef { name: "favicon" },
    ],
}];

/// The components that the host defines, with the size of each row in bytes.
pub const HOST_COMPONENTS: &[(&str, u32)] =
    &[("host:player/profile", 32), ("host:player/connection", 80)];

/// The permission that reads `host:player/*` components.
pub const PLAYERS_READ: &str = "host:players/read";
