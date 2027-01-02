//! The keys of how the worlds treat their players.

use crate::config::Key;

pub(super) const KEYS: &[Key] = &[
    Key {
        name: "pause-when-empty-seconds",
        doc: "Seconds with no player online after which the worlds stand still, as vanilla: time, blocks, mobs and drops wait, while joins, commands, chunk loading and plugin systems go on. `0` never. The management method `serversettings/pause_when_empty_seconds/set` changes it until the instance stops.",
    },
    Key {
        name: "spawn-protection",
        doc: "Blocks around the spawn point of an overworld in which only operators break, place and use blocks, as vanilla: it applies only while the operator list is not empty. `0` turns it off. The management method `serversettings/spawn_protection_radius/set` changes it until the instance stops.",
    },
    Key {
        name: "allow-flight",
        doc: "Whether a player who floats may stay. With `false`, a player in survival or adventure mode who stays in the air for more than 80 ticks without being allowed to fly is kicked, as is one who steers a boat or a mount into the air and keeps it there. Only a world with physics checks this. The management method `serversettings/allow_flight/set` changes it until the instance stops.",
    },
    Key {
        name: "gamemode",
        doc: "`survival`, `creative`, `adventure` or `spectator`: the mode of a player who joins for the first time, in a world whose table sets no `game-mode`. The management method `serversettings/game_mode/set` changes it until the instance stops. A mode that `/defaultgamemode` or a plugin set is kept in the save of the default world and replaces this key after a restart.",
    },
    Key {
        name: "force-gamemode",
        doc: "Give a player the world's `game-mode`, else `gamemode`, at every join and not only the first. The management method `serversettings/force_game_mode/set` changes it until the instance stops.",
    },
    Key {
        name: "entity-broadcast-range-percentage",
        doc: "How far away entities are shown to a player, in percent of vanilla's ranges, 10 to 1000. The view distance still limits it. The management method `serversettings/entity_broadcast_range/set` changes it until the instance stops.",
    },
];
