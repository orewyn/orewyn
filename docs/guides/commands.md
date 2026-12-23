# Commands, operators and access lists

Players type commands with `/`. Standard input takes the same lines, without or with the `/`, at operator level 4. So does [RCON](operations.md#rcon), which shows the answer.

## Become an operator

Most commands, `/gamemode` among them, need operator level 2 or more, and a player starts at level 0: such a player is told that the command does not exist. Type this in the terminal that runs the instance:

```text
op YourName
```

It lasts, because it is written to the ops file. As an operator you also have the client's game mode switcher (hold F3 and press F4) and F3+N, which work as `/gamemode` does.

## Built-in commands

| Command | Level | What it does |
|---|---|---|
| `help [command]` | 0 | Lists what you may run |
| `list` | 0 | Lists the players online |
| `me <action>` | 0 | Says what you do |
| `msg <players> <message>` (`tell`, `w`) | 0 | Sends a private message |
| `say <message>` | 2 | Says something to everyone |
| `give <players> <item> [<count>]` | 2 | Gives items; what does not fit is not kept |
| `clear [<players>] [<item>] [<count>]` | 2 | Removes items from inventories |
| `teleport` (`tp`) `[<players>] <player or x y z>` | 2 | Moves players |
| `gamemode <mode> [<players>]` | 2 | Sets the game mode |
| `seed` | 2 | Shows the seed of the world |
| `time set <day|noon|night|midnight|ticks>`, `time add <ticks>`, `time query <daytime|gametime|day>` | 2 | The time of your world |
| `setworldspawn [<x y z>]` | 2 | Sets where players appear, until the instance stops |
| `kick <players> [<reason>]` | 3 | Disconnects players |
| `ban <players> [<reason>]` | 3 | Bans players |
| `ban-ip <address or player> [<reason>]` | 3 | Bans an address |
| `banlist [players|ips]` | 3 | Shows the bans |
| `pardon <name>`, `pardon-ip <address>` | 3 | Lifts a ban |
| `whitelist on|off|list|reload|add <name>|remove <name>` | 3 | Manages the whitelist |
| `op <name>`, `deop <name>` | 3 | Gives or takes operator level 4 |
| `stop` | 4 | Stops the instance |

A player is named by name, `@s`, `@p` (both the sender) or, where many fit, `@a`. A coordinate is a number or `~` with an offset.

`setblock`, `fill` and `locate` are not there yet.

## Time

Each world has its own day cycle, 24000 ticks long. A world with storage keeps its time in `orewyn-time.json` in its folder. This is orewyn's own file: vanilla does not read it.

## Turn commands off and change levels

```toml
[commands]
disabled = ["seed"]

[commands.permissions]
"acme:warp" = 0   # who may use a plugin's named permission
```

## Operators, bans and the whitelist

The four files have vanilla's formats, so the files of a vanilla server can be copied over. They are read at start and written by the commands. Their keys are `ops-file`, `banned-players-file`, `banned-ips-file` and `whitelist-file`; see the [config reference](../reference/config.md). `white-list = true` lets in only the players on the whitelist and operators. `whitelist on` and `off` last until the instance stops.

In online mode, only players who are online can be named by `op`, `ban` and `whitelist add`, because only Mojang knows the ID of the others. In offline mode any name works.

## Commands of plugins

A plugin adds commands in its code with `#[orewyn::command]`; see [the plugin guide](sdk/events.md#commands). Two plugins that add one name stop the start. Standard input and RCON cannot run a plugin command.
