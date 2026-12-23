# Skyport lobby

A lobby on a floating steampunk island: a welcome, a sidebar and boss bar, a departures menu,
three staff NPCs who turn to look at whoever comes near (a porter by the departures board, a
clockkeeper and a dockmaster), a town bell, a billboard that says hello in one language after another, and a dock where two
players join a match world.

One package holds two plugins.

| Plugin ID | What it does |
|---|---|
| `example:lobby` | The world generator that builds the island, and the welcome, menus and effects on it |
| `example:matches` | Sends two players from the dock to a temporary match world |

Both ask for the same permissions: `host:log/write`, `host:worlds/read`,
`host:worlds/manage`, `host:players/message`, `host:players/read`, `host:display/write`,
`host:menus/write`, `host:npcs/write`, `host:clients/manage`, `host:blocks/read`, `host:blocks/write` and
`host:settings/read`.

## Install

From the repository root:

```sh
cargo xtask plugins
cp plugins/target/packages/orewyn_example_lobby.wasm /path/to/instance/plugins/
```

To try it at once, use the [example plugins config](../../../examples/example-plugins/).

## Configure

```toml
[worlds]
default = "orewyn:lobby"

[worlds."orewyn:lobby"]
generator = "example:lobby"   # builds the island; without it the world is empty
lighting  = "vanilla:lighting"
physics   = "vanilla:physics"
game-mode = "adventure"
spawn     = [0.5, 101.0, 0.5]

[plugins."example:lobby"]
scope = "world"                      # one copy in each world; needed for match worlds
worlds = ["orewyn:lobby", "example:match-*"]

[plugins."example:matches"]
worlds = ["orewyn:lobby", "example:match-*"]
```

Keep `example:match-*` in both `worlds` lists: match worlds have those names.

With `approve-all-permissions = false`, add this line to `[plugins."example:lobby"]` and
`[plugins."example:matches"]`:

```toml
permissions = { approved = ["host:log/write", "host:worlds/read", "host:worlds/manage", "host:players/message", "host:players/read", "host:display/write", "host:menus/write", "host:npcs/write", "host:clients/manage", "host:blocks/read", "host:blocks/write", "host:settings/read"] }
```

## Settings

`example:matches` has one setting. A restart applies a change.

| Setting | Default | What it does |
|---|---|---|
| `template` | none | The [template](../../../docs/guides/worlds.md#templates-and-copies) that each match world is a copy of. Without it a match world is empty |

```toml
[templates."example:arena"]
storage = "vanilla:anvil"
path    = "worlds/arena"      # a saved Anvil world
```

The settings are in `plugins/example.matches/config.toml`, which the instance writes with every key
commented out:

```toml
template = "example:arena"
```

What players find on the island is described in the
[worlds guide](../../../docs/guides/worlds.md#the-example-lobby-a-steampunk-skyport).
