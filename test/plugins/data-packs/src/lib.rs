//! `/pack-run <line>` runs a command line and tells what it returned, as `ran <result>`.
//! `/pack-list <folder>` and `/pack-read <path>` tell what the data packs hold.
//! `/pack-test <predicate>`, `/pack-modify <modifier>` and `/pack-dialog <dialog>` use one.
//! `/pack-packs` lists the packs, `/pack-reload` reads them again, `/pack-only <id>` switches on
//! that pack alone, `/pack-none` switches all off, `/pack-recipe` adds a recipe of its own, and
//! `/pack-loot`, `/pack-loot-with` and `/pack-grant` roll a loot table and grant an advancement.
//! A table, predicate, modifier and dialog are each an ID or written out.
//! `/pack-saved <structure>` tells the size of a structure that a structure block saved.
//! `/pack-game <line>` runs, resets, clears or stops a game test, and tells how a run ended.
#![no_std]

extern crate alloc;

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use orewyn::cmd::Ran;
use orewyn::data_packs;
use orewyn::events::CommandSource;
use orewyn::game_tests::Ended;
use orewyn::loot::LootContext;
use orewyn::prelude::*;
use orewyn::structure_file::Structure;
use orewyn::structures;

#[orewyn::plugin]
#[derive(Default)]
struct Packs {
    /// The source of each line that waits for its result, by its tag less one.
    asked: Vec<CommandSource>,
    /// Who waits for each run of a game test, by its tag less one.
    games: Vec<PlayerHandle>,
    /// Who waits for the reload that runs.
    reloading: Option<PlayerHandle>,
}

impl Packs {
    fn ask(
        &mut self,
        ctx: &mut Ctx,
        player: PlayerHandle,
        enabled: Option<&[&str]>,
    ) -> Result<(), Error> {
        match ctx.reload_data_packs(enabled) {
            Ok(_) => {
                self.reloading = Some(player);
                Ok(())
            }
            Err(e) => ctx.tell(player, e.message()),
        }
    }
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).trim().into()
}

#[orewyn::handlers]
impl Packs {
    #[orewyn::command("pack-packs")]
    fn packs(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        let packs = data_packs::packs()?;
        let told: Vec<String> = packs
            .iter()
            .map(|p| format!("{}={}", p.id, p.enabled))
            .collect();
        ctx.tell(cmd.player()?, &format!("packs {}", told.join(" ")))
    }

    #[orewyn::command("pack-reload")]
    fn reload(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        self.ask(ctx, cmd.player()?, None)
    }

    #[orewyn::command("pack-only <id:text>")]
    fn only(&mut self, ctx: &mut Ctx, cmd: &Command, id: &str) -> Result<(), Error> {
        self.ask(ctx, cmd.player()?, Some(&[id]))
    }

    #[orewyn::command("pack-none")]
    fn none(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        self.ask(ctx, cmd.player()?, Some(&[]))
    }

    #[orewyn::data_packs_reloaded]
    fn reloaded(&mut self, ctx: &mut Ctx, reply: &Answer<()>) -> Result<(), Error> {
        let Some(player) = self.reloading.take() else {
            return Ok(());
        };
        let told = match &reply.result {
            Ok(()) => "reloaded".into(),
            Err(e) => format!("not reloaded: {}", e.message()),
        };
        ctx.tell(player, &told)
    }

    #[orewyn::command("pack-loot <table:text>")]
    fn loot(&mut self, ctx: &mut Ctx, cmd: &Command, table: &str) -> Result<(), Error> {
        let player = cmd.player()?;
        let told = match ctx.roll_loot(table, 1) {
            Ok(stacks) => {
                let items: Vec<String> = stacks.into_iter().map(|s| s.item).collect();
                format!("loot {}", items.join(","))
            }
            Err(e) => e.message().into(),
        };
        ctx.tell(player, &told)
    }

    #[orewyn::command("pack-loot-with <table:text>")]
    fn loot_with(&mut self, ctx: &mut Ctx, cmd: &Command, table: &str) -> Result<(), Error> {
        let player = cmd.player()?;
        let world = ctx.world_of(player)?;
        let told = match ctx.roll_loot_with(world, table, &LootContext::default()) {
            Ok(items) => {
                let items: Vec<&str> = items.iter().map(Item::id).collect();
                format!("loot {}", items.join(","))
            }
            Err(e) => e.message().into(),
        };
        ctx.tell(player, &told)
    }

    #[orewyn::command("pack-grant <advancement:text>")]
    fn grant(&mut self, ctx: &mut Ctx, cmd: &Command, id: &str) -> Result<(), Error> {
        let player = cmd.player()?;
        match ctx.grant_advancement(player, id) {
            Ok(()) => Ok(()),
            Err(e) => ctx.tell(player, e.message()),
        }
    }

    #[orewyn::command("pack-recipe")]
    fn recipe(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        let recipe = r#"{"type": "minecraft:crafting_shapeless",
            "ingredients": ["minecraft:dirt"], "result": {"id": "minecraft:stick"}}"#;
        ctx.add_recipe("t:mine", recipe)?;
        ctx.tell(cmd.player()?, "added")
    }

    #[orewyn::command("pack-run <line:text>")]
    fn start(&mut self, ctx: &mut Ctx, cmd: &Command, line: &str) -> Result<(), Error> {
        let source = cmd.source().ok_or_else(|| Error::new("no source"))?;
        self.asked.push(source.clone());
        let tag = u32::try_from(self.asked.len()).unwrap_or(u32::MAX);
        cmd.run(ctx, source, line, tag)
    }

    #[orewyn::command_ran]
    fn ran(&mut self, ctx: &mut Ctx, ran: &Ran) -> Result<(), Error> {
        let at = usize::try_from(ran.tag).ok().and_then(|t| t.checked_sub(1));
        let Some(source) = at.and_then(|at| self.asked.get(at)).cloned() else {
            return Ok(());
        };
        // A line with no player behind it has nobody to tell, so it is said.
        match source.executor.as_ref().and_then(|e| e.player) {
            Some(player) => ctx.tell(player, &format!("ran {}", ran.result)),
            None => ctx.run_command(&source, &format!("say ran {}", ran.result), 0),
        }
    }

    #[orewyn::command("pack-list <folder:text>")]
    fn list(&mut self, ctx: &mut Ctx, cmd: &Command, folder: &str) -> Result<(), Error> {
        let names = data_packs::list(folder)?.join(" ");
        ctx.tell(cmd.player()?, &format!("list {names}"))
    }

    #[orewyn::command("pack-read <path:text>")]
    fn read(&mut self, ctx: &mut Ctx, cmd: &Command, path: &str) -> Result<(), Error> {
        let top = data_packs::read(path)?.map(|b| text(&b));
        let mut all = Vec::new();
        for copy in 0..data_packs::count(path)? {
            all.push(text(&data_packs::read_copy(path, copy)?));
        }
        let top = top.unwrap_or_else(|| "none".into());
        ctx.tell(cmd.player()?, &format!("read {top} of {}", all.join(",")))
    }

    #[orewyn::command("pack-test <predicate:text>")]
    fn test(&mut self, ctx: &mut Ctx, cmd: &Command, predicate: &str) -> Result<(), Error> {
        let player = cmd.player()?;
        let world = ctx.world_of(player)?;
        let context = LootContext {
            at: Some(cmd.position()),
            ..LootContext::default()
        };
        let told = match ctx.test_predicate(world, predicate, &context) {
            Ok(held) => format!("predicate {held}"),
            Err(e) => e.message().into(),
        };
        ctx.tell(player, &told)
    }

    #[orewyn::command("pack-modify <modifier:text>")]
    fn modify(&mut self, ctx: &mut Ctx, cmd: &Command, modifier: &str) -> Result<(), Error> {
        let player = cmd.player()?;
        let world = ctx.world_of(player)?;
        let item = Item::new("stick");
        let told = match ctx.modify_item(world, modifier, &item, &LootContext::default()) {
            Ok(Some(item)) => format!("{} x{}", item.id(), item.amount()),
            Ok(None) => "nothing".into(),
            Err(e) => e.message().into(),
        };
        ctx.tell(player, &told)
    }

    #[orewyn::command("pack-dialog <dialog:text>")]
    fn dialog(&mut self, ctx: &mut Ctx, cmd: &Command, dialog: &str) -> Result<(), Error> {
        let player = cmd.player()?;
        ctx.show_named_dialog(player, dialog)
            .or_else(|e| ctx.tell(player, e.message()))
    }

    /// `run <test>`, `rerun`, `reset`, `clear` or `stop`, all for one test instance block.
    #[orewyn::command("pack-game <line:text>")]
    fn game(&mut self, ctx: &mut Ctx, cmd: &Command, line: &str) -> Result<(), Error> {
        const AT: [i32; 3] = [0, 63, 3];
        let player = cmd.player()?;
        let world = ctx.world_of(player)?;
        let (op, test) = line.split_once(' ').unwrap_or((line, ""));
        match op {
            "run" | "rerun" => {
                self.games.push(player);
                let tag = u32::try_from(self.games.len()).unwrap_or(u32::MAX);
                if op == "run" {
                    ctx.run_test(world, AT, test, tag)
                } else {
                    ctx.rerun_test(world, AT, tag)
                }
            }
            "reset" => ctx.reset_test(world, AT),
            "clear" => ctx.clear_test(world, AT),
            _ => ctx.stop_tests(),
        }
    }

    #[orewyn::test_ended]
    fn ended(&mut self, ctx: &mut Ctx, ended: &Ended) -> Result<(), Error> {
        let at = usize::try_from(ended.tag)
            .ok()
            .and_then(|t| t.checked_sub(1));
        let Some(&player) = at.and_then(|at| self.games.get(at)) else {
            return Ok(());
        };
        let Ended {
            tag,
            test,
            outcome,
            required,
            ..
        } = ended;
        ctx.tell(
            player,
            &format!("ended {tag} {test} {required} {outcome:?}"),
        )
    }

    #[orewyn::command("pack-saved <structure:text>")]
    fn saved(&mut self, ctx: &mut Ctx, cmd: &Command, structure: &str) -> Result<(), Error> {
        let told = match structures::saved(structure)? {
            Some(bytes) => {
                let BlockPos { x, y, z } = Structure::read(&bytes)
                    .map_err(|e| Error::new(format!("{e}")))?
                    .size;
                format!("saved {x}x{y}x{z}")
            }
            None => "saved none".into(),
        };
        ctx.tell(cmd.player()?, &told)
    }
}
