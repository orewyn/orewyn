//! The table of built-in commands, with vanilla's names and levels.

pub(super) use super::entry::Builtin;
use super::entry::builtins;
use super::{
    backup, blocks, dialog, difficulty, effect, execute, experience, fill, forceload, function,
    game_test, gamerule, info, items, lists, locate, message, moderation, operations, place,
    players, pregenerate, profiler, recipes, sound, summon, tag, talk, transfer, waypoint, weather,
    world, worldborder,
};

builtins! {
    "help" [] 0 info::help, "Lists the commands you may run", ["", "<command:text>"];
    "list" [] 0 info::list, "Lists the players online", ["", "uuids"];
    "me" [] 0 talk::me, "Says what you do", ["<action:message>"];
    "msg" ["tell", "w"] 0 talk::msg, "Sends a private message", ["<target:players> <message:message>"];
    "say" [] 2 talk::say, "Says something to everyone", ["<message:message>"];
    "teleport" ["tp"] 2 players::teleport, "Moves entities", [
        "<destination:entity>",
        "<location:position>",
        "<targets:entities> <destination:entity>",
        "<targets:entities> <location:position>",
        "<targets:entities> <location:position> <rotation:rotation>"
    ];
    "execute" [] 2 execute::execute, "Runs a command as others, at other places and if something holds", [
        "<chain:text>"
    ];
    "function" [] 2 function::function, "Runs the functions of data packs", [
        "<name:word>",
        "<name:word> <arguments:text>"
    ];
    "return" [] 2 function::return_, "Ends a function with a value", [
        "fail", "run <command:text>", "<value:int>"
    ];
    "tag" [] 2 tag::tag, "Adds, removes and lists tags", [
        "<targets:entities> add <name:word>",
        "<targets:entities> remove <name:word>",
        "<targets:entities> list"
    ];
    "gamemode" [] 2 players::gamemode, "Sets the game mode", [
        "<mode:survival|creative|adventure|spectator>",
        "<mode:survival|creative|adventure|spectator> <targets:players>"
    ];
    "spectate" [] 2 players::spectate, "Views through an entity, or stops", [
        "",
        "<target:word>",
        "<target:word> <player:player>"
    ];
    "difficulty" [] 2 difficulty::difficulty, "Sets or asks the difficulty", [
        "",
        "<difficulty:peaceful|easy|normal|hard>"
    ];
    "gamerule" [] 2 gamerule::gamerule, "Sets or asks a game rule", [
        "<rule:word>",
        "<rule:word> <value:word>"
    ];
    "dialog" [] 2 dialog::dialog, "Shows or closes a dialog", [
        "show <targets:players> <dialog:word>",
        "clear <targets:players>"
    ];
    "give" [] 2 items::give, "Gives items to players", [
        "<targets:players> <item:item>",
        "<targets:players> <item:item> <count:int(1..6400)>"
    ];
    "effect" [] 2 effect::effect, "Gives and takes status effects", [
        "give <targets:entities> <effect:word>",
        "give <targets:entities> <effect:word> <seconds:word>",
        "give <targets:entities> <effect:word> <seconds:word> <amplifier:int(0..255)>",
        "give <targets:entities> <effect:word> <seconds:word> <amplifier:int(0..255)> <hide-particles:bool>",
        "clear",
        "clear <targets:entities>",
        "clear <targets:entities> <effect:word>"
    ];
    "experience" ["xp"] 2 experience::experience, "Gives, sets and asks experience", [
        "add <targets:players> <amount:int>", "add <targets:players> <amount:int> <unit:points|levels>",
        "set <targets:players> <amount:int(0..2147483647)>", "set <targets:players> <amount:int(0..2147483647)> <unit:points|levels>",
        "query <target:player> <unit:points|levels>"
    ];
    "clear" [] 2 items::clear, "Takes items from players", [
        "",
        "<targets:players>",
        "<targets:players> <item:item_predicate>",
        "<targets:players> <item:item_predicate> <count:int(0..6400)>"
    ];
    "recipe" [] 2 recipes::recipe, "Gives or takes recipes of the recipe book", [
        "give <targets:players> <recipe:word>",
        "take <targets:players> <recipe:word>"
    ];
    "setblock" [] 2 blocks::set_block, "Changes a block", [
        "<pos:block_pos> <block:block>",
        "<pos:block_pos> <block:block> <mode:destroy|keep|replace|strict>"
    ];
    "fill" [] 2 fill::fill, "Changes a box of blocks", [
        "<from:block_pos> <to:block_pos> <block:block>",
        "<from:block_pos> <to:block_pos> <block:block> <mode:destroy|hollow|keep|outline|strict>",
        "<from:block_pos> <to:block_pos> <block:block> replace",
        "<from:block_pos> <to:block_pos> <block:block> replace <filter:block_predicate>",
        "<from:block_pos> <to:block_pos> <block:block> replace <filter:block_predicate> <mode:destroy|hollow|outline|strict>"
    ];
    "place" [] 2 place::place, "Places a feature, a structure, jigsaws or a template", [
        "feature <feature:word>",
        "feature <feature:word> <pos:block_pos>",
        "jigsaw <pool:word> <target:word> <max-depth:int(1..20)>",
        "jigsaw <pool:word> <target:word> <max-depth:int(1..20)> <pos:block_pos>",
        "structure <structure:structure>",
        "structure <structure:structure> <pos:block_pos>",
        "template <template:word>",
        "template <template:word> <pos:block_pos>",
        "template <template:word> <pos:block_pos> <rotation:none|clockwise_90|180|counterclockwise_90>",
        "template <template:word> <pos:block_pos> <rotation:none|clockwise_90|180|counterclockwise_90> <mirror:none|left_right|front_back>",
        "template <template:word> <pos:block_pos> <rotation:none|clockwise_90|180|counterclockwise_90> <mirror:none|left_right|front_back> <integrity:decimal(0..1)>",
        "template <template:word> <pos:block_pos> <rotation:none|clockwise_90|180|counterclockwise_90> <mirror:none|left_right|front_back> <integrity:decimal(0..1)> <seed:int(-2147483648..2147483647)>",
        "template <template:word> <pos:block_pos> <rotation:none|clockwise_90|180|counterclockwise_90> <mirror:none|left_right|front_back> <integrity:decimal(0..1)> <seed:int(-2147483648..2147483647)> strict"
    ];
    "forceload" [] 2 forceload::forceload, "Keeps chunks loaded", [
        "add <x:word> <z:word>",
        "add <x:word> <z:word> <x2:word> <z2:word>",
        "remove <x:word> <z:word>",
        "remove <x:word> <z:word> <x2:word> <z2:word>",
        "remove all",
        "query",
        "query <x:word> <z:word>"
    ];
    "pregenerate" [] 4 pregenerate::pregenerate, "Generates a part of the world ahead of its players", [
        "start <radius:int(1..1000000)>",
        "start <radius:int(1..1000000)> <x:word> <z:word>",
        "start border",
        "pause",
        "resume",
        "cancel",
        "status"
    ];
    "backup" [] 4 backup::backup, "Backs up the saved worlds", ["", "list"];
    "profiler" [] 4 profiler::profiler, "Measures what each plugin costs", ["start", "stop"];
    "test" [] 2 game_test::test, "Runs the game tests of data packs", [
        "run <test:text>",
        "runclosest",
        "resetclosest",
        "stop",
        "clearall",
        "clearall <radius:int(0..1024)>"
    ];
    "locate" [] 2 locate::locate, "Finds the nearest structure, biome or point of interest", [
        "structure <structure:structure>",
        "biome <biome:biome>",
        "poi <poi:poi>"
    ];
    "transfer" [] 3 transfer::transfer, "Sends players to another instance", [
        "<hostname:word>",
        "<hostname:word> <port:int(1..65535)>",
        "<hostname:word> <port:int(1..65535)> <targets:players>"
    ];
    "instance" [] 2 transfer::switch, "Moves players to another instance of the cluster", [
        "<name:word>",
        "<name:word> <targets:players>"
    ];
    "seed" [] 2 info::seed, "Shows the seed of the world", [""];
    "version" [] 0 info::version, "Shows the versions that the instance runs", [""];
    "time" [] 2 world::time, "Sets or asks the time of day", [
        "set <marker:day|noon|night|midnight>",
        "set <ticks:int(0..2147483647)>",
        "add <ticks:int(0..2147483647)>",
        "query <what:daytime|gametime|day>"
    ];
    "waypoint" [] 2 waypoint::waypoint, "Lists and changes the waypoints of the locator bar", [
        "list",
        "modify <waypoint:player> color <color:black|dark_blue|dark_green|dark_aqua|dark_red|dark_purple|gold|gray|dark_gray|blue|green|aqua|red|light_purple|yellow|white>",
        "modify <waypoint:player> color hex <hex:word>",
        "modify <waypoint:player> color reset",
        "modify <waypoint:player> style reset",
        "modify <waypoint:player> style set <style:text>"
    ];
    "summon" [] 2 summon::summon, "Summons a mob or a lightning bolt", [
        "<entity:word>",
        "<entity:word> <pos:position>",
        "<entity:word> <pos:position> <data:text>"
    ];
    "weather" [] 2 weather::weather, "Sets the weather", [
        "clear",
        "clear <duration:word>",
        "rain",
        "rain <duration:word>",
        "thunder",
        "thunder <duration:word>"
    ];
    "worldborder" [] 2 worldborder::worldborder, "Sets or asks the world border", [
        "add <distance:word>",
        "add <distance:word> <time:word>",
        "set <distance:word>",
        "set <distance:word> <time:word>",
        "center <x:word> <z:word>",
        "damage amount <damage:word>",
        "damage buffer <distance:word>",
        "get",
        "warning distance <blocks:int(0..2147483647)>",
        "warning time <time:word>"
    ];
    "setworldspawn" [] 2 world::set_spawn, "Sets where players appear", [
        "", "<location:position>", "<location:position> <rotation:rotation>"
    ];
    "stop" [] 4 world::stop, "Stops the instance", [""];
    "save-all" [] 4 operations::save_all, "Saves the worlds and the players", ["", "flush"];
    "save-off" [] 4 operations::save_off, "Stops saving between ticks", [""];
    "save-on" [] 4 operations::save_on, "Saves between ticks again", [""];
    "setidletimeout" [] 3 operations::set_idle_timeout, "Sets the minutes after which an idle player is kicked", [
        "<minutes:int(0..2147483647)>"
    ];
    "defaultgamemode" [] 2 operations::default_game_mode, "Sets the game mode of new players", [
        "<mode:survival|creative|adventure|spectator>"
    ];
    "kick" [] 3 moderation::kick, "Disconnects players", ["<targets:players>", "<targets:players> <reason:message>"];
    "ban" [] 3 moderation::ban, "Bans players", ["<targets:players>", "<targets:players> <reason:message>"];
    "ban-ip" [] 3 moderation::ban_ip, "Bans an address", ["<target:word>", "<target:word> <reason:message>"];
    "banlist" [] 3 moderation::banlist, "Shows the bans", ["", "<list:players|ips>"];
    "pardon" [] 3 moderation::pardon, "Lifts the ban of a player", ["<name:offline_player>"];
    "pardon-ip" [] 3 moderation::pardon_ip, "Lifts the ban of an address", ["<address:word>"];
    "whitelist" [] 3 lists::whitelist, "Manages the whitelist", [
        "on", "off", "list", "reload", "add <name:offline_player>", "remove <name:offline_player>"
    ];
    "op" [] 3 lists::op, "Makes a player an operator", ["<name:offline_player>"];
    "deop" [] 3 lists::deop, "Takes operator status away", ["<name:offline_player>"];
    "tellraw" [] 2 message::tellraw, "Sends a message written as a component", [
        "<targets:players> <message:text>"
    ];
    "title" [] 2 message::title, "Shows titles and the action bar", [
        "<targets:players> clear",
        "<targets:players> reset",
        "<targets:players> title <component:text>",
        "<targets:players> subtitle <component:text>",
        "<targets:players> actionbar <component:text>",
        "<targets:players> times <fade-in:duration> <stay:duration> <fade-out:duration>"
    ];
    "playsound" [] 2 sound::playsound, "Plays a sound", [
        "<sound:word>",
        "<sound:word> <source:master|music|record|weather|block|hostile|neutral|player|ambient|voice|ui>",
        "<sound:word> <source:master|music|record|weather|block|hostile|neutral|player|ambient|voice|ui> <targets:players>",
        "<sound:word> <source:master|music|record|weather|block|hostile|neutral|player|ambient|voice|ui> <targets:players> <pos:position>",
        "<sound:word> <source:master|music|record|weather|block|hostile|neutral|player|ambient|voice|ui> <targets:players> <pos:position> <volume:decimal(0..1000000000)>",
        "<sound:word> <source:master|music|record|weather|block|hostile|neutral|player|ambient|voice|ui> <targets:players> <pos:position> <volume:decimal(0..1000000000)> <pitch:decimal(0..2)>",
        "<sound:word> <source:master|music|record|weather|block|hostile|neutral|player|ambient|voice|ui> <targets:players> <pos:position> <volume:decimal(0..1000000000)> <pitch:decimal(0..2)> <min-volume:decimal(0..1)>"
    ];
    "stopsound" [] 2 sound::stopsound, "Stops sounds", [
        "<targets:players>",
        "<targets:players> <source:word>",
        "<targets:players> <source:word> <sound:word>"
    ];
}
