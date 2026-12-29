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
        name: "enforce-whitelist",
        doc: "While the whitelist is on, kick a player who is not on it as soon as the list or the setting changes, operators included, as vanilla does. The management method `serversettings/enforce_allowlist/set` changes it until the instance stops.",
    },
    Key {
        name: "enable-status",
        doc: "Answer server list pings; `false` closes them without an answer. The management method `serversettings/status_replies/set` changes it until the instance stops.",
    },
    Key {
        name: "hide-online-players",
        doc: "Name no players in the server list; the count still shows. The management method `serversettings/hide_online_players/set` changes it until the instance stops.",
    },
    Key {
        name: "player-idle-timeout",
        doc: "Minutes without an action after which a player is kicked; `0`, the default, never. Moving, chat, commands and using items, blocks, entities or menus are actions; turning the head is none. The management method `serversettings/player_idle_timeout/set` changes it until the instance stops.",
    },
    Key {
        name: "op-permission-level",
        doc: "The level, 0 to 4, that `op` and the management protocol give a new operator who names none. The management method `serversettings/operator_user_permission_level/set` changes it until the instance stops.",
    },
    Key {
        name: "function-permission-level",
        doc: "The operator level, 0 to 4, of the functions of data packs, as vanilla's property of that name. A function may hold the commands of this level and no higher ones, else it is left out. Tick, load and reward functions, and every function that is called, run at this level or 2, whichever is higher. At 3 or 4 a pack can change who is an operator, ban players and stop the instance, also when a level 2 operator calls it.",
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
        name: "chat-signing",
        doc: "What happens to chat signatures. `require`: a player without a valid key cannot chat, while the instance is in online mode and Mojang's public keys can be read; otherwise as `relay`. `relay`: signatures are relayed, and players without a key can chat. `off`: every line is sent unsigned.",
    },
];
