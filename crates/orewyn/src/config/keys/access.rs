//! The keys of the access lists and of what operators hear.

use crate::config::Key;

pub(super) const KEYS: &[Key] = &[
    Key {
        name: "ops-file",
        doc: "The operators, in vanilla's `ops.json` format: a list of `{\"uuid\", \"name\", \"level\"}` with levels 0 to 4. It is read at start and written by `op`, `deop` and the management protocol. A missing file means that nobody is an operator.",
    },
    Key {
        name: "whitelist-file",
        doc: "The players that may join while the whitelist is on, in vanilla's `whitelist.json` format.",
    },
    Key {
        name: "banned-players-file",
        doc: "The banned players, in vanilla's `banned-players.json` format.",
    },
    Key {
        name: "banned-ips-file",
        doc: "The banned addresses, in vanilla's `banned-ips.json` format.",
    },
    Key {
        name: "user-cache-file",
        doc: "The players seen or looked up in online mode, in vanilla's `usercache.json` format, so that `op`, `ban` and `whitelist add` can name them while they are away. It keeps the last 1000, each for a month.",
    },
    Key {
        name: "pregenerate-file",
        doc: "The runs of `pregenerate` that are not finished, so that they go on after a restart. It is read once and removed when no run is left.",
    },
    Key {
        name: "white-list",
        doc: "Whether only players on the whitelist and operators may join. `whitelist on` and `off` and the management method `serversettings/use_allowlist/set` change it until the instance stops.",
    },
    Key {
        name: "broadcast-console-to-ops",
        doc: "Operators who are online see a grey line for each command of the console that changed something. The game rule `send_command_feedback` turns it off too.",
    },
    Key {
        name: "broadcast-rcon-to-ops",
        doc: "The same for the commands of RCON; `false` also keeps them out of the log that `log_admin_commands` writes.",
    },
    Key {
        name: "enforce-secure-chat",
        doc: "Require signed chat. orewyn sends chat as unsigned messages, so `true` is refused at start.",
    },
];
