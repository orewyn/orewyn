//! The documented list of keys, for `cargo xtask docs`.

/// One config key and what it does. Types and defaults come from
/// [`crate::ConfigFile::default`].
#[derive(Debug, Clone, Copy)]
pub struct Key {
    /// The TOML key.
    pub name: &'static str,
    /// What it does.
    pub doc: &'static str,
}

/// Every key, in file order.
pub const KEYS: &[Key] = &[
    Key {
        name: "bind",
        doc: "IP address to listen on.",
    },
    Key {
        name: "port",
        doc: "TCP port.",
    },
    Key {
        name: "motd",
        doc: "Message of the day in the server list.",
    },
    Key {
        name: "favicon",
        doc: "Path to a 64x64 PNG for the server list. Empty for none.",
    },
    Key {
        name: "max-players",
        doc: "Player count shown as the maximum.",
    },
    Key {
        name: "online-mode",
        doc: "Check players with the Mojang session server. `false` is for development only.",
    },
    Key {
        name: "compression-threshold",
        doc: "Compress packets of at least this many bytes. `-1` turns compression off.",
    },
    Key {
        name: "allow-transfers",
        doc: "Accept clients that arrive by a transfer from another server.",
    },
    Key {
        name: "max-connections",
        doc: "Most open connections in total.",
    },
    Key {
        name: "max-connections-per-address",
        doc: "Most open connections from one IP address.",
    },
    Key {
        name: "keep-alive-interval-ms",
        doc: "Milliseconds between keep-alives (vanilla: 15000).",
    },
    Key {
        name: "keep-alive-timeout-ms",
        doc: "Milliseconds a client has to answer a keep-alive.",
    },
    Key {
        name: "login-timeout-ms",
        doc: "Milliseconds a client has for each step before play.",
    },
    Key {
        name: "services-discovery-url",
        doc: "URL of the Minecraft services discovery document, which names the session check endpoint.",
    },
    Key {
        name: "session-timeout-ms",
        doc: "Milliseconds each request to the session service may take.",
    },
    Key {
        name: "data-dir",
        doc: "Directory created by `cargo xtask extract-data`.",
    },
    Key {
        name: "plugins.dir",
        doc: "Directory with the plugin packages (WebAssembly components). Each other key of `[plugins]` is a plugin ID: `\"vendor:name\" = false` turns a plugin and its children off, and `[plugins.\"vendor:name\"]` with `enabled` and `permissions.approved = [...]` also approves its permissions.",
    },
    Key {
        name: "plugin-limits.soft-deadline-ms",
        doc: "A plugin call over this many milliseconds logs an overrun and continues.",
    },
    Key {
        name: "plugin-limits.hard-deadline-ms",
        doc: "A plugin call over this many milliseconds traps. Must be under 25, half a tick.",
    },
    Key {
        name: "plugin-limits.memory-mib",
        doc: "Memory for each plugin copy, in MiB. A plugin that grows past it traps.",
    },
    Key {
        name: "plugin-limits.traps-before-disable",
        doc: "Traps before the host disables the plugin and the plugins that need it.",
    },
];

/// The default of a key as TOML text. A key of a table is `table.key`.
#[must_use]
pub fn default_of(name: &str) -> Option<String> {
    let table = toml::Table::try_from(crate::ConfigFile::default()).ok()?;
    let mut value = toml::Value::Table(table);
    for part in name.split('.') {
        value = value.as_table()?.get(part)?.clone();
    }
    Some(value.to_string())
}
