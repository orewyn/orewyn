# Bed Wars on Lanternfall

An example minigame plugin with its own map in the package. Four islands (Ember, Tide, Moss and
Dusk) stand around a lantern tower above the void. The map is original and is described in
[src/map.rs](src/map.rs); `loam::baked` stamps it into each chunk.

| Plugin | What it does |
|---|---|
| `example:lanternfall` | Generates the map (`loam:world-gen/api`) |
| `example:bedwars` | Runs the match; at world scope, one in each of its worlds |

## Run it

Build with `cargo loam build --release` in this folder, put the package in the instance's plugin
folder, and name the generator on a world. Set `spawn` to the waiting deck.

```toml
[worlds."loam:world"]
generator = "example:lanternfall"
spawn = [0.5, 91.0, 0.5]

# One match in each world where the plugin runs.
[plugins."example:bedwars"]
scope = "world"

# Optional: the wait before a match, 5 seconds without it.
[plugins."example:bedwars".settings]
countdown-seconds = "10"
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

The instance has no damage, health, knockback or inventory yet, so the plugin keeps health and
purse itself and shows them in the sidebar. A client holds no items: an empty hand places the
wool that the purse counts.

## Test it

`cargo loam test` here runs the match in [tests/scenario.rs](tests/scenario.rs).
