//! The keys of the `[cluster]` table.

use crate::config::Key;

/// The keys of the table, a group of [`crate::config::KEYS`].
pub(crate) const KEYS: &[Key] = &[
    Key {
        name: "cluster.name",
        doc: "Name of this instance, as given to `orewyn certs`; plugins read it through `host:instance/read`. Needed by every mode but `standalone`.",
    },
    Key {
        name: "cluster.certificates",
        doc: "Folder with `ca.pem`, `<name>.pem` and `<name>.key`.",
    },
    Key {
        name: "cluster.listen",
        doc: "IP address and port where a game instance accepts links from proxies, and a service instance from game instances. Open it to a private network only.",
    },
    Key {
        name: "cluster.games",
        doc: "The game instances of a proxy, each as `name = \"host:port\"`.",
    },
    Key {
        name: "cluster.external",
        doc: "The external instances of a proxy, Paper or vanilla servers, each as a table `[cluster.external.<name>]` with `address = \"host:port\"` and `forwarding`. `forwarding = \"velocity\"` sends the instance the player's address, UUID, name and skin with Velocity's modern forwarding, signed with the secret of `forwarding.secret-file` or `OREWYN_FORWARDING_SECRET`, and refuses a player whom the instance does not ask it for. `\"none\"`, the default, sends nothing: use it for vanilla. A proxy plugin sends a player to one by its name. A name must not be in `cluster.games` too. The instance must run with `online-mode=false` and must be reachable by the proxy only.",
    },
    Key {
        name: "cluster.fallback",
        doc: "Where a proxy takes the players of a game instance whose link ends: names of `cluster.games` or `cluster.external`, tried in order. Empty, the default, tries every linked game instance by name.",
    },
    Key {
        name: "cluster.transfer-to",
        doc: "The `host:port` that a proxy which stops sends its players to, as their clients reach it: another proxy, or the load balancer in front of them. The proxy there must have `allow-transfers` on. Empty, the default, disconnects the players.",
    },
    Key {
        name: "cluster.service",
        doc: "The service instance that a game instance links to, as one `name = \"host:port\"`. Empty for none.",
    },
    Key {
        name: "cluster.outbox",
        doc: "The file where a game instance with a `cluster.service` keeps the writes that wait for the service instance. It is created when missing. Each instance needs its own, on a local disk.",
    },
];
