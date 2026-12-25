# Satchel: shapes and other helpers

Preview: this API changes before 0.7.3.

`orewyn::satchel` holds helpers that plugins on other platforms take from shared libraries: shapes, particle patterns and animated effects, text drawn in blocks, blueprints, schematics, structure files, cooldowns and player NPCs. A helper computes and never calls the host. The crate lives in [orewyn/satchel](https://github.com/orewyn/satchel), with its [guide](https://github.com/orewyn/satchel/blob/main/docs/guides/satchel.md), [particle effects guide](https://github.com/orewyn/satchel/blob/main/docs/guides/effects.md) and [design](https://github.com/orewyn/satchel/blob/main/docs/design/satchel.md); its kitchen sink plugin shows every helper. The SDK pins one commit of it, so a plugin depends on `orewyn-sdk` only.

This page covers what the SDK adds around it.

## Placing shapes, block text, schematics and structures

`ctx.set_blocks` takes at most 32768 blocks in a tick. For more, these calls write over as many ticks as it takes, 16384 blocks in each (permission `host:blocks/write`):

- `ctx.fill(world, &positions, state, updates)` sets one state at the positions of a shape or of block text.
- `ctx.paste(world, &schematic, at)` places a schematic with its air and block entities, its lowest corner at `at` plus its offset. It also needs `host:blocks/read`.
- `ctx.place(world, &structure, at)` places a vanilla structure file (`.nbt`, as a structure block saves it), read with `orewyn::satchel::structure::Structure::read`, its lowest corner at `at`. It places the block entities too, such as a filled chest, and needs `host:blocks/read`. A position that the file leaves out (a `structure_void`) keeps its block. It does not turn or mirror the structure, spawn its entities or upgrade data of an older version.
- `ctx.build(world, blocks, block_entities, updates)` takes any list; `ctx.building()` says how much still waits.

Builds queue behind each other and a reload forgets them.

```rust
use orewyn::prelude::*;
use orewyn::satchel::geom::BlockPos;
use orewyn::satchel::shapes::{self, Fill};

fn dome(ctx: &mut Ctx, world: WorldHandle) -> Result<(), Error> {
    let glass = ctx.block_state("minecraft:glass")?;
    let shell = shapes::sphere(BlockPos::new(0, 80, 0), 30.0, Fill::Hollow)
        .map_err(|e| Error::new(e.to_string()))?;
    ctx.fill(world, &shell, glass, false)
}
# let _ = dome;
```

A plugin has no files, so a structure comes with the package:

```rust,ignore
use orewyn::prelude::*;
use orewyn::satchel::structure::Structure;

fn house(ctx: &mut Ctx, world: WorldHandle) -> Result<(), Error> {
    let house = Structure::read(include_bytes!("../house.nbt"))
        .map_err(|e| Error::new(e.to_string()))?;
    ctx.place(world, &house, [0, 64, 0])
}
```

## Player NPCs

`orewyn::satchel::npc::Npc` describes a player entity that no client controls. `ctx.spawn_npc` puts it in a world and needs `host:npcs/write` in `orewyn.toml`. Each plugin numbers its NPCs in each world: spawning a number again moves or changes that NPC, so spawn them whenever the plugin starts.

```rust
use orewyn::satchel::geom::Vec3;
use orewyn::satchel::npc::Npc;
use orewyn::prelude::*;

/// A guide who looks at a player.
fn guide(ctx: &mut Ctx, world: WorldHandle, player_eyes: Vec3) -> Result<(), Error> {
    let guide = Npc::new("Guide", Vec3::new(2.5, 64.0, 0.5)).looking_at(player_eyes);
    ctx.spawn_npc(world, 1, &guide)
}
# let _ = guide;
```

- Without a skin the client shows one of its default skins. `Npc::skin(value, signature)` takes the signed `textures` property of a Mojang profile (`https://sessionserver.mojang.com/session/minecraft/profile/<id>?unsigned=false`); a client shows no skin without the signature. Get them from a [profile lookup](data.md#look-up-profiles), or put both strings in the plugin or in its settings.
- A player sees the NPCs of its world within the view distance. They are not in the tab list.
- `ctx.remove_npc(world, number)` takes one away. They also go when the world unloads or the plugin is disabled.
- A hit or a use of an NPC is the event [`orewyn:player/attack` or `interact-entity`](events.md#fights), with an `Entity` target that has your plugin ID and the NPC's number.

The NPC can also be dressed and animated. All of this needs `host:npcs/write`, does nothing for a number with no NPC, and the settings stay when you spawn the number again.

```rust
use orewyn::prelude::*;

/// A guard: armed, with no name tag, in the skin of whoever looks, waving at one player.
fn guard(ctx: &mut Ctx, world: WorldHandle, viewer: PlayerHandle) -> Result<(), Error> {
    let worn = [
        (NpcSlot::MainHand, Item::new("iron_sword")),
        (NpcSlot::Head, Item::new("iron_helmet")),
    ];
    ctx.equip_npc(world, 1, &worn)?;
    ctx.show_npc_name(world, 1, false)?;
    ctx.npc_viewer_skin(world, 1, true)?;
    ctx.animate_npc(world, 1, NpcAnimation::Swing)?;
    ctx.turn_npc(world, 1, viewer, (90.0, 0.0))
}
# let _ = guard;
```

- `equip_npc` gives all that the NPC holds and wears; an empty list takes everything off.
- `animate_npc` plays `Swing`, `SwingOffHand` or `Hurt` for those who see the NPC.
- `turn_npc` turns it for one viewer only, until the NPC moves or the viewer gets it again. The viewer must already see it.
- `show_npc_name(.., false)` hides the tag. A client hides tags by name, so a player or another NPC with the same name loses its tag too.
- `npc_viewer_skin` shows each viewer the NPC in the viewer's own skin. In offline mode a player has no signed skin and sees the NPC's own.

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

## Clicks, hovers, translations and fonts

A `Text` can also act on a click, show something on hover, be translated by the client, name a key binding, and set a font and a shadow colour ([ADR i0509](../../adr/i0509-rich-text-parts.md)). Each call below sets its part on every span that has none yet, as `color` does. The texts of events carry the parts too, such as the MOTD, a chat format and the reason of a refused login, and a reaction reads them ([ADR i0965](../../adr/i0965-parts-in-event-texts.md)).

```rust
use orewyn::text::{Rgb, Text};

let line = Text::plain("[Home]")
    .run_command("/home")
    .hover(Text::plain("Go home"))
    .then(Text::plain(" [Site]").open_url("https://example.org"))
    .then(Text::plain(" [Prize]").hover_item("diamond", 3))
    .then(Text::translate("death.attack.lava", [Text::plain("Ann")]))
    .then(Text::keybind("key.jump"))
    .then(Text::plain("small").font("uniform").shadow(Rgb(0, 0, 0), 128));
assert_eq!(line.0.len(), 6);
```

| Method | What the client does |
|---|---|
| `run_command`, `suggest_command` | A click sends the command, after asking when it needs an operator level, or puts it into the chat field |
| `on_click` | A click tells your plugin, without a command ([events](events.md#clicks-in-messages)) |
| `open_url`, `copy_to_clipboard` | A click asks to open an `http` or `https` address, or copies |
| `hover`, `hover_item` | The mouse shows a text, or an item's tooltip |
| `Text::translate`, `Text::keybind` | The words are a translation key with arguments, or the player's key for a binding |
| `insertion` | A shift-click puts the words into the chat field |
| `font`, `shadow` | The font, and the colour of the shadow |

Messages, the action bar, titles, boss bars, the scoreboard, the tab list, menu and dialog texts and item names carry these parts. The host refuses a part that the client cannot read, such as another kind of address or an item that does not exist. The texts of `orewyn:status`, which events use for the MOTD, chat formats and kick messages, carry colours and styles only. Item names and lore are not checked by the host, as for other item components.
