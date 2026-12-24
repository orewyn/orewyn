---
name: orewyn-extension
description: Use when adding game logic to an orewyn plugin: event handlers, decisions, bands, queries, components, write grants, the command buffer, the database and text.
---
Preview: this API changes before 0.7.3.

# Add game logic

An extension reacts to events and reads and writes data. Start from `orewyn-plugin-start` if the crate does not exist.

## Steps

1. Subscribe in the manifest, then write the handler. The macro fails the build when they disagree.
2. Return only decisions the event allows. Each event has its own `Decisions<E>`.
3. Read and write data through a query declared in the manifest.
4. Test with `orewyn-testing`.

```toml manifest
[[plugin]]
id = "acme:visits"
version = "0.1.0"
kind = "extension"
band = "cosmetic"

[plugin.permissions]
request = ["host:players/read"]

[plugin.events."orewyn:status/ping"]
sets = ["motd"]

[plugin.components."acme:visits/seen"]
size = 4

[plugin.queries.players]
read = ["host:player/profile", "acme:visits/seen"]
write = ["acme:visits/seen"]
```

## Decision kinds by merge rule

The events reference lists each field and its rule ([events reference](../../docs/reference/events.md)).

| Rule | Kinds | Meaning |
|---|---|---|
| veto | `allow`, `cancel` | any cancel wins; only the admin band allows |
| value | `override`, `set`, `modify` | one value wins by band and rank |
| set operations | `add`, `remove` | combined |
| pipeline | `transform` | steps run in order |

Two plugins that `set` one field in one band conflict, and the instance does not start. The admin ranks them in `events.rank` or moves one with `band`. A plugin that only changes looks uses the `cosmetic` band.

## Handlers, queries, components

- `#[orewyn::on("event")]` decides, `#[orewyn::react("event")]` reacts after the decision, `#[orewyn::on_world("event")]` handles a world event, `#[orewyn::tick]` runs a system (only for a plugin that declares a query), `#[orewyn::message]` and `#[orewyn::start]` exist too. See `orewyn::events` and `orewyn::handles`.
- `ctx.query("name")` gives the rows. `column::<u32>("component")` is a slice; `q.players()` gives each row's `PlayerHandle`; `q.rows()` counts.
- `ctx.write("query", "component", &values)` writes the whole column once, with one value for each row. The component must be in the query's `write` list.
- A component the plugin defines (`components`) is its own. To write another plugin's component, ask for the permission `host:components/write:<component>`; the admin approves it. Several plugins can share a component by naming the same ID in `components`; their sizes must agree. `host:` components belong to the host and are read only.
- The command buffer (`orewyn::commands`) holds `ctx.info`, `ctx.warn`, `ctx.raise` and, with `host:players/message`, `ctx.tell` (`orewyn::messages`). It runs after the call, and a call that traps loses it.
- A player's client (`orewyn::clients`, a `world-plugin` or `scoped-plugin` crate): with `host:clients/manage`, `ctx.kick(player, reason)`, `ctx.teleport(player, [x, y, z], [yaw, pitch])` (a setback: the host drops the client's moves until it confirms, and the position is the target from this tick), `ctx.set_game_mode(player, GameMode::Creative)` (sets the vanilla abilities of the mode too) and `ctx.set_abilities(player, abilities)`. With `host:clients/read`, `ctx.game_mode(player)`, `ctx.abilities(player)` (`flying` follows the client), `ctx.client_info(player)` (a `ClientInfo`: brand, registered channels, locale and the other client settings) and `ctx.latency(player)` (`Some(ms)` once a keep-alive came back) and `ctx.stance(player)` (a `Stance`: `sneaking`, `sprinting`, `swimming`, `gliding`); these may run in decide. Changes apply after the call, so a read in the same tick still sees the old value. Every plugin in one package asks for every permission that the package's component imports.
- Temporary worlds (`orewyn::messages` and `orewyn::temporary`, `host:worlds/manage`): `ctx.create_world(name, spawn)` makes an empty one; `ctx.create_world_from(name, &WorldOptions::template("acme:arena"))` makes a copy of a template that the admin declares in `[templates."acme:arena"]` (`spawn`, `generator` and `seed` are the other options). It exists from the next tick. `ctx.move_player(player, world)` moves a player to the spawn point of a world and `ctx.move_player_to(player, world, [x, y, z])` to a position, also in the world the player is in. Nether and end portals link the worlds that share a save, with no plugin; `orewyn:player/portal` decides each travel. `ctx.reset_world(world)` puts the template back and raises `orewyn:world/reset`; `ctx.save_template(world, id, path)` (`host:templates/write`) keeps a copy as a new template. A template is an Anvil folder or a Polar or Slime file, and a saved copy has the format of its template.
- Client events: `#[orewyn::on("orewyn:player/move")]` gets each movement packet (`PlayerMove`: `player`, `seq`, `position`, `rotation`, `on_ground`, `horizontal_collision`) and may `Decisions::new().cancel()` to set the client back; the manifest needs `sets = ["cancel"]`. `ctx.ping(player, number)` (`host:clients/manage`) is answered as `orewyn:player/pong`; react with `#[orewyn::react("orewyn:player/pong")]` on a `&Reaction<PlayerPong>`. `seq` orders moves against pongs.
- Movement validation: in a world with physics (`physics = "vanilla:physics"`) the instance checks each move after the decisions. A decide handler sees every move, including those the instance then refuses; a react handler sees only accepted ones. A refused move and a cancelled one set the client back the same way, so do not set it back again. A plugin cannot make the instance accept a refused move: to launch a player, `teleport` or change abilities.
- Custom payloads: `ctx.send_payload(player, "acme:hello", bytes)` (`host:clients/manage`); at most 32767 bytes, else the error says so.
- What a client does (`world-plugin` or `scoped-plugin` crate): `orewyn:player/swing` (`PlayerSwing`), `dig` (`PlayerDig`: `stage`, `block`, `face`), `use-on-block` (`PlayerUseOnBlock`, how a client places a block), `use-item` (`PlayerUseItem`), `held-slot` (`PlayerHeldSlot`, `slot` 0 to 8) and `payload` (`PlayerPayload`: `channel`, `data`). Each has `player` and `seq` (packet order across types; one type arrives per batch). `dig`, `use-on-block`, `use-item` and `container-click` take `Decisions::new().cancel()`; a cancelled one reaches no react handler. A dig or placement that nothing cancels changes the world in creative and survival mode (the instance checks reach and break time); a refused one reaches no react handler. In other game modes nothing changes. Values are client claims.
- What blocks do by themselves: `orewyn:block/flow` (`BlockFlow`), `orewyn:block/spread` (`BlockSpread`) and `orewyn:block/grow` (`BlockGrow`), each with `from`, `to` and `state`, and `Decisions::new().cancel()`. A kind of change that a plugin watches happens one tick later than in vanilla.
- Portals: `orewyn:player/portal` (`PlayerPortal`: `player`, `portal` (`PortalKind::Nether` or `End`), `block`, `to`, the linked world ID). `Decisions::new().cancel()` or `.set_target("acme:lobby")`; manifest `decide = { cancel = ["cancel"], to = ["set"] }`. A target that does not exist refuses the travel. It is raised in the world that the player leaves, and a watched travel starts one tick later.\n- Chat: `orewyn:player/chat` (`PlayerChat`: `player`, `seq`, `message`). Decisions: `cancel()`, `set_message(..)`, `set_format(Text)` with `{name}` and `{message}` placeholders, `add_recipient(p)`, `remove_recipient(p)` (every player receives by default). Manifest: `decide = { cancel = ["cancel"], message = ["set"], format = ["set"], recipients = ["remove"] }`, only the kinds you use. The message is plain text; never read it as markup.
- Commands: `#[orewyn::command]`, the manifest key `named-permissions` and `orewyn:player/command` are in `orewyn-commands`.
- World time (`host:worlds/read`): `ctx.world_time(world)` is the time of day in ticks, counted over all days; one day is 24000.
- Real inventories: `orewyn:player/container-click` (`PlayerContainerClick`: `window` 0 for the player's own inventory, `block` `Some([x, y, z])` for an open container, `slot`, `button`, `mode` as `ClickMode`). Cancel it and no item moves; the client gets the true contents back. To keep a container shut, cancel `orewyn:player/container-open` (`PlayerContainerOpen`, `block`). `container-craft` (`PlayerContainerCraft`: `window`, `block`, `item`, `count`, `all`) and `container-drag` (`PlayerContainerDrag`: `window`, `block`, `slots`) are cancellable too, and `container-close` (`PlayerContainerClose`) is react only. It differs from a menu click: a menu never moves an item and cannot be cancelled.
- Menus (`orewyn::menus`, `host:menus/write`): `ctx.open_menu(player, n, &Menu::new(rows, title).item(slot, MenuItem::new("bread").count(8).name(text).lore(text)))` opens menu `n` of the plugin or changes it in place; `ctx.close_menu(player, n)`. A click moves no item. React to `PlayerMenuClick` (`plugin`, `menu`, `slot`, `button`, `shift`) and `PlayerMenuClosed` (`#[orewyn::react("orewyn:player/menu-click")]`), and compare `plugin` with your own ID. `ctx.operator_level(player)` (`host:clients/read`) is 1 to 4 from `ops.json`, or 0.
- Player NPCs (`host:npcs/write`): `ctx.spawn_npc(world, n, &npc)` with an `Npc` of `orewyn::satchel::npc` and `ctx.remove_npc(world, n)`; see `orewyn-satchel`. A click on one raises no event yet.
- Entities (`orewyn::entities`, `host:entities/write` and `read`, a `world-plugin` or `scoped-plugin` crate): `ctx.spawn_entity(world, n, "armor_stand", [x, y, z], [yaw, pitch])` (any vanilla type but `player`; `n` is your number, one set for each world, at most 1024 entities), `ctx.teleport_entity`, `ctx.remove_entity`, and `ctx.attach_component(world, n, "acme:score", &bytes)` / `detach_component` for components your manifest defines. All apply at the end of the tick. `ctx.entity(world, n)` (`Option<EntityState>`) and `ctx.entity_component` read what the last tick left. `#[orewyn::on_world("orewyn:world/entity-spawned")]` and `entity-removed` report every entity but players, NPCs and falling blocks, also dropped items; read `event.entity`, never `event.player`. Query rows include entities with the component; keep your number in it to tell them apart. Entities are not saved.
- Display (`orewyn::display`, `host:display/write`): `ctx.tell_styled(player, &text)` keeps colours and styles, `ctx.action_bar(player, &text)`, `ctx.title(player, &title, &subtitle, [fade_in, stay, fade_out])` in ticks, `ctx.clear_title(player)`, `ctx.boss_bar(player, n, &name, progress, BarColor::Red, notches)` (shows or changes the plugin's bar number `n`; progress 0 to 1; notches 0, 6, 10, 12 or 20) and `ctx.remove_boss_bar(player, n)`; `ctx.sidebar(player, &title, &lines)` (at most 15 lines, top first; the sidebar is one place, the last call wins), `ctx.clear_sidebar(player)`, `ctx.team(player, "red", &Team::new().prefix(p).suffix(s).color("red").member("Steve"))` (on this player's client; each plugin names its own teams) and `ctx.remove_team(player, "red")`; `ctx.particle(player, "flame", at, spread, count)` (a particle without options; at most 1000; a name the client does not know is dropped), and `ctx.show(player, &frame)` for an `orewyn::satchel::fx::Frame` (colours, options, velocities, many particles in one call; see `orewyn-satchel`). `ctx.tell` stays plain.
- Blocks (`orewyn::blocks`, `host:blocks/read`, a `world-plugin` or `scoped-plugin` crate): `ctx.block_state("minecraft:oak_log[axis=y]")` (a bare name, or a name with every property) gives a `BlockState` and `ctx.block_state_name(state)` the name; `ctx.block(world, [x, y, z])` gives `Option<BlockState>`, and `ctx.blocks(world, &positions)`, `ctx.biomes(world, &positions)` read many positions in one call (use the batch for loops); `ctx.height(world, HeightKind::WorldSurface, [x, z])` gives the y of the first free block above the column; `ctx.collide(world, &[BoxMove::player(feet, motion, on_ground)])` gives how far each box gets before the blocks stop it (an error in a world without `physics`). `ctx.light(world, &positions)` gives `Option<Light>` (`sky`, `block`) and `ctx.block_entities(world, &[[cx, cz]])` the block entities (`at`, `nbt`) of chunks. `None` means the chunk is neither loaded nor fetched: a read never loads one. To read other chunks, `ctx.fetch_chunks(world, &[[cx, cz]])` (chunk positions, at most 64 per plugin and tick, not in decide) returns a `Ticket`; the next tick `#[orewyn::fetched]` gets `&orewyn::blocks::Fetched` (`ticket`, `result`: whether each chunk is stored), and the reads see those chunks during that tick only, so copy what you need into your state. It reads the template or storage and never generates. These reads may run in decide. Reads see the chunks as of the end of the last tick that changed them. `ctx.set_blocks(world, &[([x, y, z], state)], updates)` (`host:blocks/write`, not in decide) sets blocks at the end of the tick (a temporary world loads the chunks that it writes, also far from every player, and a write waits where its generator has still to finish a chunk, so a read does not see it at once; a world with storage leaves out a block in a chunk that is not loaded), at most 32768 per plugin and tick; a larger call fails and writes nothing. For more, `ctx.build(world, blocks, block_entities, updates)` writes 16384 blocks a tick until done (`ctx.fill` for one state at satchel shape positions, `ctx.paste` for a schematic, `ctx.building()` for what waits; a reload forgets them). `ctx.set_block_entities(world, &entities)` writes `orewyn::blocks::BlockEntity` values (NBT naming its `id`) after the blocks, at most 4 MiB a tick. With `updates` the neighbours react.
- Saving and exporting (`orewyn::storage`, `host:storage/write`, a `world-plugin` or `scoped-plugin` crate, not in decide): `ctx.save_world(world)` writes a persistent, not read-only world now; `ctx.set_stored_blocks(world, &[([x, y, z], state)], updates)` also reaches stored chunks that are not loaded (at most 64 chunks per tick); `ctx.export_world(world, ExportFormat::Polar, "exports/lobby.polar", None)` writes `Anvil`, `Polar`, `Slime` or `Schem` (which needs `Some((corner, corner))`) to a new relative path beside the tick, and `ctx.export_status(path)` is `Ok(false)` while it runs.
- Structures (`orewyn::structures`, `host:structures/read`, a `world-plugin` or `scoped-plugin` crate, not in decide): `ctx.locate_structure(world, "minecraft:stronghold", [x, y, z], 100)` is `/locate structure` and returns a `Ticket`; the answer arrives in a later tick at `#[orewyn::located]` as `&orewyn::structures::Located` (`ticket`, `result: Result<Option<[i32; 3]>, Error>`). Keep the ticket with whoever asked. `None` means none within the radius (placement cells, at most 100) or a world without structures; y is 0 for most structures. Each village type is its own structure (`village_plains`, `village_desert`, ...). At most 4 searches of a plugin are open. The world needs a generator with structures: `vanilla:overworld`, `vanilla:nether` or `vanilla:end`.
- Offline mode (`orewyn::instance`, `host:instance/read`, a `world-plugin` or `scoped-plugin` crate, also in decide): `ctx.offline_mode()` is true when players join without an account (`online-mode = false` and no proxy).
- Pictures (`orewyn::images`, `host:images/render`, a `world-plugin` or `scoped-plugin` crate, not in decide): `ctx.render_image(world, &view)` returns a `Ticket`; the PNG arrives in a later tick at `#[orewyn::rendered]` as `&orewyn::images::Rendered` (`ticket`, `result: Result<Vec<u8>, Error>`). `View::perspective(position, fov)` or `View::orthographic(position, height_in_blocks)`, then `.looking(yaw, pitch)` (as a player's; pitch 90 is down), `.size(w, h)` (at most 1024 a side), `.distance(blocks)` (at most 256), `.cut_above(y)` to show interiors. At most 2 renders of a plugin are open. Only loaded chunks show, each block as a cube of one colour. Serve the bytes over HTTP (below) to show them.
- Loot tables (`orewyn::loot`, `host:loot/write`, a `world-plugin` or `scoped-plugin` crate): edit in `#[orewyn::react("orewyn:loot/load")] fn load(&mut self, ctx: &mut Ctx, _: &Reaction<'_, LootLoad>)` (first tick and after reloads; instance scope only). `ctx.add_loot_pool(table, name, pool_json)` appends a pool, `ctx.set_loot_table(table, json)` adds or replaces a table, `ctx.vanilla_loot_table(table)` reads vanilla's; JSON is vanilla's data pack form and anything the server cannot run is an error. `ctx.roll_loot(table, seed)` gives `LootStack`s (`item`, `count`, `components`) without tool, entity or place; not for edits in decide. The game itself rolls the tables of containers when they are first opened, and of broken blocks.
- Settings and files from the admin (`orewyn::settings`, `host:settings/read`, may run in decide): each plugin has a folder, `plugins/<namespace>.<name>/`. `ctx.setting("key")` gives a value of its `config.toml` as text, `ctx.setting_as::<f64>("key")` parses, `ctx.setting_keys()` lists them; `ctx.config_files()` and `ctx.config_file("kits/pvp.toml")` read any file of the folder. Ship defaults in the manifest, `[plugin.files]` with a path and its text for each, and the instance writes the ones that are missing. A list value arrives comma-separated; a restart applies a change. Plugins never open files themselves.
- HTTP (`orewyn::http`, `host:http/serve`, a `world-plugin` or `scoped-plugin` crate, instance scope only): `#[orewyn::http]` gets `&orewyn::http::Incoming` for each request under `/<namespace>/<name>/`; answer with `ctx.respond(incoming.id, &Response::new(200).body("text/plain", "hi"))`, now or in a later call within 30 s (the plugin is called only when something arrives for it). Not in decide. The instance checks no password and no `Origin`: check them yourself. Request body at most 1 MiB, response 8 MiB. The admin sets `[http] enabled = true`. See the [plugins guide](../../docs/guides/plugins.md#serve-http).
- The shared database (`orewyn::db`, `host:database/use`, a `world-plugin` or `scoped-plugin` crate): `ctx.migrate(&[Migration::new(1, "name", sql)])` in `#[orewyn::start]`, `ctx.execute(sql, &[Value::Int(1)])`, `ctx.transaction(vec![Statement::new(sql, &params).expect(1)])`. `?` is a parameter, `{{name}}` the plugin's table. A call returns a `Ticket` and the reply arrives in a later tick at `#[orewyn::database]` as `&orewyn::db::Reply`; never expect a result in the same call, and not in decide. Never edit a migration that has run. A `[plugin.database]` table asks for a `prefix`, `suffix` or `schema`. See the [database guide](../../docs/guides/database.md).
- `text!("{}", n).color("gold")` builds styled text (`orewyn::text`); `orewyn::text::mini` and `orewyn::text::legacy` parse tags and `&` codes (`orewyn-satchel`). `orewyn::random` gives a seeded generator, and `orewyn::components` has `Row` and `Rows`.

```rust,ignore
// skills/orewyn-extension/examples/visits/src/lib.rs
#[orewyn::plugin]
struct Template {
    pings: u32,
}
```

## Never

Do not use a clock, `HashMap`, threads or files; use `ctx.tick()` and `BTreeMap`. Do not call a contract from a decide handler unless it is read only; call from a system.

## Does not cover

Commands: `orewyn-commands`. Contracts: `orewyn-contracts`. Shapes and other pure helpers: `orewyn-satchel`. Scopes: `orewyn-scopes`. State across reload: `orewyn-reload`. Guides: [events](../../docs/guides/sdk/events.md), [data](../../docs/guides/sdk/data.md), [concepts](../../docs/guides/sdk/concepts.md).
