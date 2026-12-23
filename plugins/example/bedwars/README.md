# Bed Wars on Lanternfall

A Bed Wars minigame with its own map in the package. Four islands (Ember, Tide, Moss and Dusk)
stand around a lantern tower above the void. The map is original and is described in
[src/map.rs](src/map.rs).

| Plugin ID | What it does |
|---|---|
| `example:lanternfall` | Generates the map |
| `example:bedwars` | Runs the match |

Both ask for the same permissions: `host:blocks/read`, `host:blocks/write`,
`host:clients/manage`, `host:display/write`, `host:menus/write`, `host:players/message`,
`host:players/read`, `host:settings/read` and `host:worlds/read`.

## Install

From the repository root:

```sh
cargo xtask plugins
cp plugins/target/packages/orewyn_example_bedwars.wasm /path/to/instance/plugins/
```

## Configure

Name the generator on a world, set `spawn` to the waiting deck, and list the worlds that hold a
match. Without `worlds`, the match runs in the default world only.

```toml
[worlds]
default = "orewyn:world"

[worlds."orewyn:world"]
generator = "example:lanternfall"
spawn = [0.5, 91.0, 0.5]

[plugins."example:bedwars"]
scope = "world"                   # one match in each listed world
worlds = ["orewyn:world"]           # an entry can end with *
```

The settings are in `plugins/example.bedwars/config.toml`, which the instance writes with every key
commented out:

```toml
countdown-seconds = 10
```

| Setting | Default | What it does |
|---|---|---|
| `countdown-seconds` | `5` | The wait before a match starts |

A restart applies a change to a setting.

With `approve-all-permissions = false`, add this line to `[plugins."example:bedwars"]`, and add
a `[plugins."example:lanternfall"]` table with the same line:

```toml
permissions = { approved = ["host:blocks/read", "host:blocks/write", "host:clients/manage", "host:display/write", "host:menus/write", "host:players/message", "host:players/read", "host:settings/read", "host:worlds/read"] }
```

## Play

A match starts when players of two teams are in the world.

- Stand at your forge (the iron block behind your spawn) for iron, and at the lantern tower for
  crystals.
- Right click the smithing table with an empty hand to open the shop: wool, a sharper blade,
  armour.
- Right click a block to place wool against it. Only wool that players placed, and the beds of
  other teams, can be broken.
- Swing at an enemy within reach to hit. A fall into the void is death.
- While your bed stands you return after 5 seconds. Without it you are out. The last team wins,
  and the map resets.

## What it leaves out

The plugin keeps health and purse itself and shows them in the sidebar. A client holds no items:
an empty hand places the wool that the purse counts.

## Working on it

`cargo orewyn test` in this folder runs the match in [tests/scenario.rs](tests/scenario.rs).
