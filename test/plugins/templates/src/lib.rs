//! Drives the temporary worlds of the template tests, one step for each player that joins. A
//! failed step is told to the player.
#![no_std]
extern crate alloc;

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use orewyn::prelude::*;
use orewyn::schematic::Schematic;

const TEMPLATE: &str = "test:arena";
/// A block in the template's chunks, above its ground.
const AT: [i32; 3] = [1, 70, 1];
/// Where the schematic test puts its copy.
const PASTE_AT: [i32; 3] = [10, 63, 1];
/// The tag of the entities that `undo` takes away.
const UNDO_TAG: u32 = 7;
/// Where the far-write test writes, and the spawn point beside it.
const FAR: [i32; 3] = [4000, 70, 1];
const BY_FAR: &str = "4000.5 71 0.5";
/// Where the waiting-write tests write: a chunk that no player has been near, and the spawn
/// point beside it.
const UNSEEN: [i32; 3] = [81, 70, 1];
const BY_UNSEEN: &str = "81.5 71 1.5";
/// A spawn point far outside the template.
const OUTSIDE: &str = "80.5 70 0.5";

#[orewyn::plugin(id = "test:templates")]
#[derive(Default)]
struct Templates {
    joined: u32,
    first: Option<(WorldHandle, PlayerHandle)>,
    /// The void world and the generated one of the far-write test.
    far: Option<(WorldHandle, WorldHandle)>,
}

fn options(template: &str, generator: Option<&str>, spawn: &str) -> WorldOptions {
    WorldOptions {
        spawn: String::from(spawn),
        generator: generator.map(String::from),
        ..WorldOptions::template(template)
    }
}

impl Templates {
    fn create(
        ctx: &mut Ctx,
        player: PlayerHandle,
        name: &str,
        options: &WorldOptions,
    ) -> Result<WorldHandle, Error> {
        let world = ctx.create_world_from(name, options)?;
        ctx.move_player(player, world)?;
        Ok(world)
    }

    /// For the export test: writes a stored block that no player has loaded yet, at [`AT`] or
    /// at the `export-at` setting, `x y z`, and exports the lobby to the folder of the
    /// `export-to` setting, or to the file of `export-file`.
    fn export(ctx: &mut Ctx, dir: &str) -> Result<(), Error> {
        let gold = ctx.block_state("minecraft:gold_block")?;
        let lobby = ctx.world("orewyn:lobby")?;
        let at = ctx.setting("export-at").unwrap_or_default();
        let n: Vec<i32> = at.split(' ').filter_map(|v| v.parse().ok()).collect();
        let at = match n[..] {
            [x, y, z] => [x, y, z],
            _ => AT,
        };
        ctx.set_stored_blocks(lobby, &[(at, gold)], false)?;
        let path = ctx
            .setting("export-file")
            .unwrap_or_else(|| format!("{dir}/spawn.schem"));
        let (from, to) = Self::region(ctx);
        let region = Some((from.into(), to.into()));
        ctx.export_world(lobby, ExportFormat::Schem, &path, region)
    }

    /// The box of the `export-box` setting, `x y z x y z`, or one around [`AT`].
    fn region(ctx: &mut Ctx) -> ([i32; 3], [i32; 3]) {
        let text = ctx.setting("export-box").unwrap_or_default();
        let n: Vec<i32> = text.split(' ').filter_map(|v| v.parse().ok()).collect();
        match n[..] {
            [a, b, c, d, e, f] => ([a, b, c], [d, e, f]),
            _ => ([0, 70, 0], [1, 70, 1]),
        }
    }

    /// For the schematic test: places the schematic of the `paste` setting, in hex, with its
    /// origin at [`PASTE_AT`]. With a `tag`, `undo` takes its entities away.
    fn paste(ctx: &mut Ctx, hex: &str, tag: Option<u32>) -> Result<(), Error> {
        let bytes: Vec<u8> = (0..hex.len() / 2)
            .filter_map(|i| u8::from_str_radix(hex.get(i * 2..i * 2 + 2)?, 16).ok())
            .collect();
        let schematic = Schematic::read(&bytes).map_err(|e| Error::new(format!("{e}")))?;
        let world = ctx.world("orewyn:world")?;
        let shift = |p: [i32; 3]| [0, 1, 2].map(|i| PASTE_AT[i] + p[i]);
        let mut blocks = Vec::new();
        for (pos, name) in schematic.blocks() {
            blocks.push((shift([pos.x, pos.y, pos.z]), ctx.block_state(name)?));
        }
        ctx.build(world, blocks, Vec::new(), false)?;
        match tag {
            Some(tag) => ctx.restore_entities_tagged(world, PASTE_AT, &schematic.entities, tag),
            None => ctx.restore_entities(world, PASTE_AT, &schematic.entities),
        }
    }

    /// For the far-write test: makes a void world and a generated one, writes into both while
    /// nobody is near, then sends a player to each.
    fn write_far(&mut self, ctx: &mut Ctx, player: PlayerHandle) -> Result<(), Error> {
        let gold = ctx.block_state("minecraft:gold_block")?;
        match (self.joined, self.far) {
            (1, _) => {
                let mut options = WorldOptions {
                    spawn: String::from(BY_FAR),
                    ..WorldOptions::default()
                };
                let void = ctx.create_world_from("test:void-far", &options)?;
                options.generator = Some(String::from("test:other"));
                let made = ctx.create_world_from("test:made-far", &options)?;
                self.far = Some((void, made));
            }
            (2, Some((void, made))) => {
                ctx.set_blocks(void, &[(FAR, gold)], false)?;
                ctx.set_blocks(made, &[(FAR, gold)], false)?;
            }
            (3, Some((void, _))) => ctx.move_player(player, void)?,
            (_, Some((_, made))) => ctx.move_player(player, made)?,
            _ => {}
        }
        Ok(())
    }

    /// For the test of an instance with only void worlds: builds in a void world without a
    /// template, and sends the player there.
    fn build_void(ctx: &mut Ctx, player: PlayerHandle) -> Result<(), Error> {
        let gold = ctx.block_state("minecraft:gold_block")?;
        let options = WorldOptions {
            spawn: String::from("0.5 71 0.5"),
            ..WorldOptions::default()
        };
        let world = Self::create(ctx, player, "test:built", &options)?;
        ctx.set_blocks(world, &[(AT, gold)], false)
    }

    /// For the waiting-write tests: writes to a chunk that is not loaded in a new world, made
    /// by the `generator` setting from the template of the `from` one, and at once exports it to
    /// the file of `export-file` or saves it as a template at `save-waiting`, which the next
    /// player sees.
    fn write_waiting(&self, ctx: &mut Ctx, player: PlayerHandle, path: &str) -> Result<(), Error> {
        if self.joined > 1 {
            let saved = options("test:saved", None, BY_UNSEEN);
            Self::create(ctx, player, "test:c", &saved)?;
            return Ok(());
        }
        let gold = ctx.block_state("minecraft:gold_block")?;
        let options = WorldOptions {
            template: ctx.setting("from"),
            generator: ctx.setting("generator"),
            ..WorldOptions::default()
        };
        let world = ctx.create_world_from("test:a", &options)?;
        ctx.set_blocks(world, &[(UNSEEN, gold)], false)?;
        if let Some(file) = ctx.setting("export-file") {
            let region = Some((UNSEEN.into(), UNSEEN.into()));
            return ctx.export_world(world, ExportFormat::Schem, &file, region);
        }
        ctx.save_template(world, "test:saved", path)
    }

    fn step(&mut self, ctx: &mut Ctx, player: PlayerHandle) -> Result<(), Error> {
        let gold = ctx.block_state("minecraft:gold_block")?;
        let arena = options(TEMPLATE, None, "");
        match self.joined {
            1 => {
                let world = Self::create(ctx, player, "test:a", &arena)?;
                ctx.set_blocks(world, &[(AT, gold)], false)?;
                self.first = Some((world, player));
            }
            2 => {
                Self::create(ctx, player, "test:b", &arena)?;
            }
            3 => {
                if let Some((world, _)) = self.first {
                    ctx.reset_world(world)?;
                }
            }
            4 => {
                if let Some((world, _)) = self.first {
                    ctx.set_blocks(world, &[([2, 70, 2], gold)], false)?;
                    let path = ctx.setting("save-to").unwrap_or_default();
                    ctx.save_template(world, "test:saved", &path)?;
                }
            }
            5 => {
                Self::create(ctx, player, "test:c", &options("test:saved", None, ""))?;
            }
            6 => {
                let made = options(TEMPLATE, Some("test:other"), OUTSIDE);
                Self::create(ctx, player, "test:made", &made)?;
            }
            7 => {
                Self::create(ctx, player, "test:void", &options(TEMPLATE, None, OUTSIDE))?;
            }
            _ => {
                Self::create(ctx, player, "test:none", &options("test:missing", None, ""))?;
            }
        }
        Ok(())
    }
}

#[orewyn::handlers(id = "test:templates")]
impl Templates {
    #[orewyn::on_world("orewyn:world/player-entered")]
    fn entered(&mut self, ctx: &mut Ctx, event: &WorldEvent) {
        // The schematic test acts on a chat message, not on joins.
        if !event.other_world.is_empty() || ctx.setting("paste").is_some() {
            return;
        }
        self.joined += 1;
        let done = if let Some(path) = ctx.setting("save-waiting") {
            self.write_waiting(ctx, event.player, &path)
        } else if let Some(dir) = ctx.setting("export-to") {
            Self::export(ctx, &dir)
        } else if ctx.setting("void").is_some() {
            Self::build_void(ctx, event.player)
        } else if ctx.setting("far").is_some() {
            self.write_far(ctx, event.player)
        } else {
            self.step(ctx, event.player)
        };
        if let Err(e) = done {
            let _ = ctx.tell(event.player, &format!("failed: {e}"));
        }
    }

    #[orewyn::react("orewyn:player/chat")]
    fn chat(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerChat>) {
        let Some(hex) = ctx.setting("paste") else {
            return;
        };
        let done = match r.event.message.as_str() {
            "paste" => Self::paste(ctx, &hex, None),
            "paste tagged" => Self::paste(ctx, &hex, Some(UNDO_TAG)),
            "undo" => ctx
                .world("orewyn:world")
                .and_then(|w| ctx.remove_restored_entities(w, UNDO_TAG)),
            _ => return,
        };
        if let Err(e) = done {
            let _ = ctx.tell(r.event.player, &format!("failed: {e}"));
        }
    }

    #[orewyn::on_world("orewyn:world/reset")]
    fn reset(&mut self, ctx: &mut Ctx, event: &WorldEvent) {
        if let Some((_, player)) = self.first {
            let _ = ctx.tell(player, &format!("reset {}", event.world));
        }
    }
}
