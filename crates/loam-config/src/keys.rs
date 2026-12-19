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
];
