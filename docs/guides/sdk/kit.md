# The kit: shapes and other helpers

Preview: this API changes before 0.7.3.

`orewyn::kit` holds helpers that plugins on other platforms take from shared libraries. A kit helper computes and never calls the host: it gives you positions, points or a yes or no, and you hand them to whatever host call consumes them. The same input gives the same output on every instance and in every replay. Why each helper exists, and what still waits for host features, is in [the kit design](../../design/sdk-kit.md).

The [example lobby](../worlds.md#the-example-lobby-a-steampunk-skyport) uses every module: `plugins/example/lobby` builds its island with `shapes`, `blocktext` and `schematic`, draws with `patterns` and limits abilities with `cooldowns`. A generator places kit positions into its chunks itself; a game plugin sets them with `ctx.set_blocks`, as the departure clock at the dock does with `blocktext`.

## Positions

`kit::geom::BlockPos` is a block position and `kit::geom::Vec3` a point in blocks. `Vec3::rotate_yaw` turns a point the way a player turns: 0 faces south, 90 faces west.

## Shapes

`kit::shapes` gives the block positions of a shape, ordered by `y`, then `z`, then `x`. `Fill::Hollow` keeps only the blocks that touch the outside.

```rust
use orewyn::kit::geom::BlockPos;
use orewyn::kit::shapes::{self, Fill, TooLarge};

fn arena(centre: BlockPos) -> Result<usize, TooLarge> {
    let dome = shapes::sphere(centre, 12.5, Fill::Hollow)?;
    let floor = shapes::cylinder(centre, 12.5, 1, Fill::Solid)?;
    let frame = shapes::edges(centre.offset(-2, 0, -2), centre.offset(2, 4, 2))?;
    let beam = shapes::line(centre, centre.offset(0, 12, 0))?;
    Ok(dome.len() + floor.len() + frame.len() + beam.len())
}
# assert!(arena(BlockPos::new(0, 64, 0)).is_ok());
```

| Function | Shape |
|---|---|
| `cuboid(a, b, fill)` | The box from `a` to `b`, both included |
| `walls(a, b)` | The four vertical sides of the box |
| `edges(a, b)` | The twelve edges of the box |
| `sphere(centre, radius, fill)` | Offsets at most `radius` long; 1 gives 7 blocks, 2.5 a round ball |
| `cylinder(base, radius, height, fill)` | Standing on `base`; hollow is the side wall only |
| `circle(centre, radius)` | A horizontal ring one block thick |
| `line(from, to)` | From `from` to `to`, in order |

A shape whose bounding box holds more than `shapes::MAX_VOLUME` blocks, or which yields more than `shapes::MAX_BLOCKS`, returns `TooLarge` at once: a plugin call has a deadline ([limits](limits.md)). Split a large build across ticks.

Set the blocks with `ctx.set_blocks` (`host:blocks/write`), at most 32768 a tick; the kit does not split a larger shape over ticks yet.

## Particle patterns

`kit::patterns` gives points, in blocks, for particle effects. Each pattern takes the number of points it should yield, at most `patterns::MAX_POINTS`, and fails with `TooMany` above it.

```rust
use orewyn::kit::geom::Vec3;
use orewyn::kit::patterns::{self, TooMany};

fn aura(feet: Vec3, yaw: f64) -> Result<Vec<Vec3>, TooMany> {
    let mut points = patterns::helix(feet, 0.8, 2.0, 3.0, 60)?;
    points.extend(patterns::polygon(feet, 1.2, 5, 8)?);
    patterns::rotate(&mut points, feet, yaw);
    Ok(points)
}
# assert_eq!(aura(Vec3::new(0.5, 64.0, 0.5), 45.0).map(|p| p.len()), Ok(100));
```

| Function | Points |
|---|---|
| `circle(centre, radius, points)` | A horizontal circle, from `+x` towards `+z` |
| `helix(base, radius, height, turns, points)` | A rising spiral; the last point is at `height` |
| `line(from, to, spacing)` | Both ends, at most `spacing` apart |
| `sphere(centre, radius, points)` | Spread evenly over the surface, bottom to top |
| `polygon(centre, radius, sides, per_side)` | The outline of a regular polygon |
| `rotate(points, pivot, yaw)` | Turns points about a vertical line, as a player turns |
| `arc`, `polyline`, `bezier`, `spline`, `star`, `spiral`, `heart`, `rose`, `lissajous`, `lightning` | Curves and figures |
| `disc`, `dome`, `torus`, `cone`, `cylinder`, `box_edges`, `ball` | Surfaces, solids and clouds |
| `text(message, pixel)`, `art(rows, ink, pixel)` | Upright pictures, readable from `+z` |
| `sample(points, formula)` | Any formula over 0 to 1 |

Show the points with `ctx.particle(player, "flame", [p.x, p.y, p.z], [0.0; 3], 1)` for each point `p`, or a larger spread and count for a cloud ([0.0.11](../../milestones/0.0.11.md)).

To animate and colour these points (timelines, keyframes, gradients, presets) use `kit::fx`: [particle effects](effects.md).

## Text to blocks

`kit::blocktext` draws a string with a bitmap `Font` and gives the block positions. `top_left` is the block that a reader sees at the text's top left, and `facing` is the side the text is read from: on a wall it runs down, on a floor (`Up`) or a ceiling (`Down`) its top is to the north.

```rust
use orewyn::kit::blocktext::{Font, Spacing};
use orewyn::kit::geom::{BlockPos, Facing};
use orewyn::kit::shapes::TooLarge;

fn banner(spawn: BlockPos) -> Result<Vec<BlockPos>, TooLarge> {
    let (font, title) = (Font::banner(), "LOBBY");
    // Centre the text over the spawn point, two blocks per pixel.
    let half = i32::try_from(font.width(title, Spacing::Proportional)?).unwrap_or(0);
    font.render(title, spawn.offset(-half, 24, -10), Facing::South, 2, Spacing::Proportional)
}
# assert!(banner(BlockPos::new(0, 64, 0)).is_ok_and(|b| !b.is_empty()));
```

`font.pixels(text, spacing)` gives the lit pixels as `(column, row)` if you want to draw them some other way, for example as particles. `font.height()` is the number of rows, descenders included. One call draws at most `blocktext::MAX_CHARS` characters at a scale of at most `blocktext::MAX_SCALE`.

### The five fonts

| Font | Rows | Characters | Looks like |
|---|---|---|---|
| `Font::classic()` | 8 | Basic Latin and Latin-1 | Heavy, the 8×8 of `font8x8` |
| `Font::tiny()` | 5 | ASCII, capitals only | 3 wide, for small signs |
| `Font::pixel()` | 9 (7 and 2 descender rows) | ASCII | Thin 5×7, the everyday font |
| `Font::serif()` | 9 (7 and 2 descender rows) | ASCII | Serifs, for plaques |
| `Font::banner()` | 10 | ASCII, capitals only | Strokes two blocks thick, for big titles |

A character that a font lacks draws as its capital, else as `?`, so `tiny` and `banner` draw lowercase text in capitals.

### Your own font

`Font::parse` reads a font from text, one glyph a line: the character, a space, then its rows from the top, split by `/`, with `#` for a block and `.` for none. Lines that are empty or start with `//` are skipped. Every glyph has the same number of rows and each has its own width, up to `blocktext::MAX_GLYPH_SIZE` either way; a font holds at most `blocktext::MAX_GLYPHS` glyphs. Keep a font in your package and read it with `include_str!`.

```rust
use orewyn::kit::blocktext::{Font, FontError, Spacing};

fn symbols() -> Result<Font, FontError> {
    // A heart and a smaller dot, five rows each.
    Font::parse("h .#.#./#####/#####/.###./..#..\n. ./././#/.")
}
# assert!(symbols().is_ok_and(|f| f.width("h.h", Spacing::Proportional) == Ok(13)));
```

The error names the line and the `Problem`. A font with no `?` draws nothing for a character it lacks. Parse once and keep the `Font`: the built-in fonts but `classic` are parsed on each call to their function too.

## Blueprints

`orewyn::kit::blueprint::Blueprint` is a build as data: `fill` paints a box between two corners and `set` one block, later boxes win, and `block_at` reads it back. Use it to [bake a world into a plugin](generators.md#bake-a-world-into-a-plugin).

## Schematics

`kit::schematic::Schematic::read` reads a Sponge schematic (`.schem`, versions 2 and 3), the format the common world editors save. A plugin has no files, so the bytes come from your package (`include_bytes!`) or from another plugin. You get the size, the offset, the palette and each block's state, by `y`, then `z`, then `x`.

```rust
use orewyn::kit::geom::BlockPos;
use orewyn::kit::schematic::{Error, Schematic};

fn solid_blocks(bytes: &[u8], at: BlockPos) -> Result<Vec<(BlockPos, String)>, Error> {
    let house = Schematic::read(bytes)?;
    let [ox, oy, oz] = house.offset;
    Ok(house
        .blocks()
        .filter(|(_, state)| *state != "minecraft:air")
        .map(|(p, state)| (at.offset(p.x + ox, p.y + oy, p.z + oz), String::from(state)))
        .collect())
}
# assert!(solid_blocks(&[], BlockPos::default()).is_err());
```

A schematic over `shapes::MAX_VOLUME` blocks, or that inflates past `schematic::MAX_BYTES`, fails with an `Error` that names the problem; nothing is read in part. Block entities, entities and biomes are not read yet.

## Cooldowns and rate limits

`kit::cooldowns` measures time in ticks, because a plugin has no clock: pass `ctx.tick()`. `Cooldowns<K>` holds one cooldown per key, and `RateLimit<K>` allows at most `max` uses per key in any window of ticks. Keys are any ordered type, such as a `PlayerHandle`.

```rust
use orewyn::kit::cooldowns::{Cooldowns, RateLimit, seconds};
use orewyn::prelude::*;

struct Abilities {
    dash: Cooldowns<PlayerHandle>,
    shouts: RateLimit<PlayerHandle>,
}

impl Abilities {
    fn dash(&mut self, ctx: &Ctx, player: PlayerHandle) -> Result<(), u64> {
        self.dash.try_use(player, ctx.tick(), seconds(5))
    }

    fn shout(&mut self, ctx: &Ctx, player: PlayerHandle) -> bool {
        self.shouts.try_use(player, ctx.tick())
    }
}
# let _ = (Abilities::dash, Abilities::shout);
# let _ = Abilities { dash: Cooldowns::new(), shouts: RateLimit::new(3, seconds(10)) };
```

Both live in the plugin's memory. Call `prune(now)` now and then so that players who left do not pile up, and write `Cooldowns::iter` in a save hook and `Cooldowns::insert` in the restore hook if cooldowns must survive a reload ([reload](reload.md)).

## Player NPCs

`orewyn::kit::npc::Npc` describes a player entity that no client controls. `ctx.spawn_npc` puts it in a world and needs `host:npcs/write` in `orewyn.toml`. Each plugin numbers its NPCs in each world: spawning a number again moves or changes that NPC, so spawn them whenever the plugin starts.

```rust
use orewyn::kit::geom::Vec3;
use orewyn::kit::npc::Npc;
use orewyn::prelude::*;

/// A guide who looks at a player.
fn guide(ctx: &mut Ctx, world: WorldHandle, player_eyes: Vec3) -> Result<(), Error> {
    let guide = Npc::new("Guide", Vec3::new(2.5, 64.0, 0.5)).looking_at(player_eyes);
    ctx.spawn_npc(world, 1, &guide)
}
# let _ = guide;
```

- Without a skin the client shows one of its default skins. `Npc::skin(value, signature)` takes the signed `textures` property of a Mojang profile (`https://sessionserver.mojang.com/session/minecraft/profile/<id>?unsigned=false`); a client shows no skin without the signature. A plugin has no network, so put both strings in the plugin or in its settings.
- A player sees the NPCs of its world within the view distance. They are not in the tab list.
- `ctx.remove_npc(world, number)` takes one away. They also go when the world unloads or the plugin is disabled.
- A click on an NPC reaches no plugin yet.

## Formatted text

`orewyn::text` builds the SDK's `Text` from the formats plugin authors write in configs and messages. Colours are the sixteen names or hex (`#ff8800`).

```rust
use orewyn::text::{Rgb, gradient, legacy, mini};

let motd = mini("<gold>orewyn</gold> <gray>|</gray> <gradient:#55ff55:#5555ff>a modular cluster</gradient>");
let old = legacy("&aGreen &lbold&r plain &#ff8800orange", '&');
let rainbow = gradient("Rainbow", &[Rgb(0xff, 0, 0), Rgb(0, 0xff, 0), Rgb(0, 0, 0xff)], 0);
assert_eq!(motd.plain_text(), "orewyn | a modular cluster");
assert_eq!(old.plain_text(), "Green bold plain orange");
assert_eq!(rainbow.0.len(), 7);
```

`mini` reads a subset of [MiniMessage](https://docs.advntr.dev/minimessage/format.html): colour tags (`<red>`, `<#ff8800>`, `<color:red>`), style tags (`<b>`, `<i>`, `<u>`, `<st>`, `<obf>` and their long names), `<gradient:a:b:...>`, closing tags and `<reset>`. A tag it does not know stays as text, and `\<` is a plain `<`. `legacy` reads `&` or `§` codes, with `&#rrggbb` for hex; a colour code clears the style, as the client does.

The status ping's MOTD takes a `Text` now; `ctx.tell_styled`, `ctx.title`, `ctx.action_bar`, `ctx.boss_bar` and `ctx.sidebar` take one ([0.0.11](../../milestones/0.0.11.md)).
