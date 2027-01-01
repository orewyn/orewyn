//! The keys at the top level of the file.

use crate::config::Key;

pub(super) const KEYS: &[Key] = &[
    Key {
        name: "config-version",
        doc: "The version of the config schema that the file is written for. It stays 0 until Orewyn 1.0, and a file without it is version 0. The versions 1 to 3 of earlier builds are read as 0. A higher number is refused.",
    },
    Key {
        name: "mode",
        doc: "What this instance is: `standalone` (players join it), `proxy` (holds the players of a cluster), `game` (runs worlds and plugins behind a proxy) or `service` (keeps the data that a cluster shares). `bind` and `port`, where players connect, are used by `standalone` and `proxy`.",
    },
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
        doc: "Message of the day in the server list. The management method `serversettings/motd/set` changes it until the instance stops.",
    },
    Key {
        name: "favicon",
        doc: "Path to a 64x64 PNG for the server list. Empty for none.",
    },
    Key {
        name: "max-players",
        doc: "Most players at once, shown in the server list. An operator with `bypassesPlayerLimit` joins past it. The management method `serversettings/max_players/set` changes it until the instance stops.",
    },
    Key {
        name: "online-mode",
        doc: "Check players with the Mojang session server. `false` is for development only.",
    },
    Key {
        name: "prevent-proxy-connections",
        doc: "Refuse a login from another IP address than the one the player joined Mojang from, as vanilla's property of this name does: it shuts out many players behind a VPN or proxy. It has no effect with `online-mode = false` or with `forwarding.mode = \"velocity\"`. Behind a load balancer set `proxy-protocol-trusted`, so that the player's own address is compared. Read at start.",
    },
    Key {
        name: "compression-threshold",
        doc: "Compress packets of at least this many bytes. `-1` turns compression off.",
    },
    Key {
        name: "allow-transfers",
        doc: "Accept clients that arrive by a transfer from another server. The management method `serversettings/accept_transfers/set` changes it until the instance stops.",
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
        name: "proxy-protocol-trusted",
        doc: "Addresses and networks of the TCP load balancers in front of the game port, such as `[\"10.0.0.5\", \"10.1.0.0/16\"]`. When it is not empty, every connection must come from one of them and start with a PROXY protocol header, version 1 or 2, and the address in the header is the player's address for limits, bans and plugins; any other connection is closed. Empty, the default, is off. Only list addresses that nobody else can send from. Read at start.",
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
        name: "pre-play-timeout-ms",
        doc: "Milliseconds a client has in total to reach play after it connects. A client that takes longer is disconnected.",
    },
    Key {
        name: "max-logins-per-address-per-minute",
        doc: "Logins a minute that one address may start; an IPv6 `/64` counts as one address. A minute of logins may come at once. A login over the limit is refused with a reason before the key exchange and the session check. Server list pings do not count.",
    },
    Key {
        name: "max-packets-per-second",
        doc: "Packets a second that a client in play may send on average. A burst of up to 7 seconds of packets passes; a client that sends more is disconnected with `disconnect.spam`.",
    },
    Key {
        name: "chat-spam-threshold-seconds",
        doc: "How fast a player may chat before the instance disconnects them with `disconnect.spam`, as vanilla's property of the same name. Each message counts as one second, and the count falls in real time. A player whose count reaches this number is disconnected: with `10`, the tenth message sent at once. `0` is no limit. Operators are never disconnected.",
    },
    Key {
        name: "command-spam-threshold-seconds",
        doc: "The same limit for commands, which count apart from chat.",
    },
    Key {
        name: "services-discovery-url",
        doc: "URL of the Minecraft services discovery document, which names the session check endpoint. It must be `https`; `http` is accepted only for a loopback address, for tests.",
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
