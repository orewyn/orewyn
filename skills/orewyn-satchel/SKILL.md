---
name: orewyn-satchel
description: Use when an orewyn plugin needs pure helpers from orewyn::satchel: block positions of spheres, cylinders, cuboids and lines, particle point patterns and animated particle effects, text drawn in blocks, MiniMessage tags, legacy colour codes and gradients, tick cooldowns and rate limits, schematics, player NPCs, and what waits for host features.
---
Preview: this API changes before 0.7.3.

# Use the satchel helpers

`orewyn::satchel` is the SDK's set of pure helpers, in place of the shared libraries that plugins on other platforms use (WorldEdit shapes, XParticle, FastBoard). A satchel helper computes and never calls the host. Guide: [docs/guides/sdk/satchel.md](../../docs/guides/sdk/satchel.md). Design and survey: [the satchel design](https://github.com/orewyn/satchel/blob/main/docs/design/satchel.md).

## Steps

1. Pick the helper: `orewyn::satchel::shapes` for block positions, `orewyn::satchel::patterns` for particle points, `orewyn::satchel::blocktext` for text drawn in blocks, `orewyn::satchel::geom` for `BlockPos`, `Vec3` and `Facing`.
2. Handle the limit error: a shape over `MAX_VOLUME` or `MAX_BLOCKS` returns `TooLarge`, a pattern over `MAX_POINTS` returns `TooMany`, at once instead of running past the call's deadline.
3. Rely on the order: shapes come by `y`, then `z`, then `x`; a line comes from its start. Two copies of a plugin get the same list.
4. Place a list with `ctx.fill`, which writes it over as many ticks as it takes (`orewyn-extension`).

```rust,fn
use orewyn::satchel::geom::BlockPos;
use orewyn::satchel::shapes::{self, Fill};

let tower = shapes::cylinder(BlockPos::new(0, 64, 0), 3.5, 10, Fill::Hollow);
let ring = shapes::circle(BlockPos::new(0, 74, 0), 5.0);
assert!(tower.is_ok() && ring.is_ok());
```

```rust,fn
use orewyn::satchel::geom::Vec3;
use orewyn::satchel::patterns;

let mut halo = patterns::circle(Vec3::new(0.5, 66.0, 0.5), 0.6, 24).unwrap_or_default();
patterns::rotate(&mut halo, Vec3::new(0.5, 66.0, 0.5), 90.0);
assert_eq!(halo.len(), 24);
```

Text in blocks is a `Font` method: `font.render(text, top_left, facing, scale, spacing)`; `facing` is the side it is read from, and `font.width` helps centre it. Five fonts come with the kit: `Font::classic()` (8 rows, Latin-1), `Font::tiny()` (3×5), `Font::pixel()` (5×7), `Font::serif()` and `Font::banner()` (10 rows, thick); `tiny` and `banner` have capitals only.

```rust,fn
use orewyn::satchel::blocktext::{Font, Spacing};
use orewyn::satchel::geom::{BlockPos, Facing};

let sign = Font::serif().render("Go", BlockPos::new(0, 70, 5), Facing::North, 1, Spacing::Fixed);
assert!(sign.is_ok_and(|b| b.iter().all(|p| p.z == 5)));
```

A plugin's own font is text for `Font::parse`, one glyph a line: the character, a space, then rows split by `/` with `#` and `.`. Keep it in the package and `include_str!` it.

```rust,fn
use orewyn::satchel::blocktext::Font;

let font = Font::parse("o ###/#.#/###\nx #.#/.#./#.#");
assert!(font.is_ok_and(|f| f.height() == 3));
```

## Particle effects

`orewyn::satchel::fx` animates points: a `Layer` (points, a `Particle`, modifiers such as `spin`, `scale`, `reveal`, `morph`, `fly`, `colors`), an `Effect` of layers, a `Stage` that runs effects, `presets`. Show a frame with `ctx.show(player, &frame)`, not one `ctx.particle` per point. Guide: [the effects guide](https://github.com/orewyn/satchel/blob/main/docs/guides/effects.md).

```rust,fn
use orewyn::satchel::fx::{Anchor, Color, Effect, Layer, Particle};
use orewyn::satchel::geom::Vec3;
use orewyn::satchel::patterns;

let ring = patterns::circle(Vec3::default(), 1.5, 32).unwrap_or_default();
let halo = Layer::new(ring, Particle::dust(Color::hex(0xff_cc00), 1.0))
    .lasts(100)
    .spin(Vec3::new(0.0, 1.0, 0.0), 5.0);
let frame = Effect::new().layer(halo).frame(0, &Anchor::at(Vec3::new(0.5, 66.0, 0.5)));
assert_eq!(frame.dots().len(), 32);
```

## Cooldowns

`orewyn::satchel::cooldowns::Cooldowns` and `orewyn::satchel::cooldowns::RateLimit` count in ticks: pass `ctx.tick()` as `now`, and `seconds(n)` for a duration. `try_use` fails with the ticks left and changes nothing. Call `prune` now and then; save `iter()` in `#[orewyn::save]` if cooldowns must survive a reload (`orewyn-reload`). A cooldown only answers when asked; to run code later or on a repeat, use a timer (`ctx.after`, `ctx.every`, see `orewyn-extension`).

```rust,fn
use orewyn::satchel::cooldowns::{Cooldowns, seconds};

let mut heal: Cooldowns<u64> = Cooldowns::new();
assert!(heal.try_use(1, 0, seconds(10)).is_ok());
assert_eq!(heal.try_use(1, 50, seconds(10)), Err(150));
```

## Schematics

`Schematic::read(bytes)` in `orewyn::satchel::schematic` reads a `.schem` (Sponge versions 2 and 3); `blocks()` yields each position and block state, and `offset` says where the origin sits. Embed the file with `include_bytes!`: a plugin has no files.

```rust,fn
use orewyn::satchel::schematic::Schematic;

assert!(Schematic::read(b"not gzip").is_err());
```

## Blueprints

`orewyn::satchel::blueprint::Blueprint` is a build as data (`fill`, `set`, `block_at`). To bake a world into a plugin with it, read `orewyn-generator`.

## Player NPCs

`orewyn::satchel::npc::Npc` is a player entity that no client controls. `ctx.spawn_npc(world, number, &npc)` spawns or changes it and needs `host:npcs/write`; `ctx.remove_npc(world, number)` removes it. Spawn a plugin's NPCs whenever it starts: the same number never doubles. `skin(value, signature)` takes a signed Mojang `textures` property; without it the skin is a default one. A lookup gives a player's skin (`ctx.look_up_profile`, see orewyn-extension). A hit or use of one is `orewyn:player/attack` or `interact-entity` (`HitTarget::Entity` with your plugin ID and the number), so a shop or selector can stand on one; dressing and animating it (`ctx.equip_npc`, `animate_npc`, `turn_npc`, `show_npc_name`, `npc_viewer_skin`) is in orewyn-extension, as is `ctx.npc_look`, which makes it another kind of entity.

```rust,fn
use orewyn::satchel::geom::Vec3;
use orewyn::satchel::npc::Npc;

let guide = Npc::new("Guide", Vec3::new(0.5, 64.0, 0.5)).looking_at(Vec3::new(0.5, 65.6, 8.0));
assert_eq!(guide.name, "Guide");
```

## Formatted text

`orewyn::text::mini` parses MiniMessage-style tags, `orewyn::text::legacy` parses `&` codes, and `orewyn::text::gradient` colours each character along `orewyn::text::Rgb` stops. All three give a `Text`; unknown tags stay as text. Show it with `ctx.tell_styled`, `ctx.action_bar` or `ctx.title` (`host:display/write`, see `orewyn-extension`); `ctx.tell` drops the styles. A `Text` also takes clicks (`run_command`, which makes the client ask an operator before an operator command, `suggest_command`, `open_url`, `copy_to_clipboard`, and `on_click(id, data, uses, lasts)` for a `PlayerMessageClick` of your plugin, only in `tell_styled`), `hover(text)`, `hover_item(id, count)`, `insertion`, `font` and `shadow`, and `Text::translate(key, args)` and `Text::keybind(binding)` make parts that the client fills in. Event texts (MOTD, chat format, refusal reason) carry these parts too, and a reaction reads them.

```rust,fn
let motd = orewyn::text::mini("<gold>Welcome</gold> <gradient:red:blue>home</gradient>");
let config = orewyn::text::legacy("&cRed &lalert", '&');
assert_eq!(motd.plain_text(), "Welcome home");
assert_eq!(config.plain_text(), "Red alert");
```

## What waits for the host

Set the blocks of a shape or of block text with `ctx.fill(world, &positions, state, updates)` a schematic with `ctx.paste(world, &schematic, at)` and a vanilla structure file (`.nbt`) with `ctx.place(world, &structure, at)`, read with `Structure::read(include_bytes!(..))` from `orewyn::satchel::structure`: all split over ticks and need `host:blocks/write` (`paste` and `place` also `host:blocks/read`). `place` keeps the blocks where the file has a `structure_void`, and does not rotate, mirror or spawn entities. Menus (0.2.2) and holograms (0.3.0) need host features that are not built yet. Sidebars, teams and particles are on `Ctx` (`orewyn-extension`): draw particles with `ctx.show`. Do not work around them with a plugin of your own; the design lists each one.

## Does not cover

Event handlers and text: `orewyn-extension`. Tests: `orewyn-testing`.
