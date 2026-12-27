//! `/pack-run <line>` runs a command line and tells what it returned, as `ran <result>`.
//! `/pack-list <folder>` and `/pack-read <path>` tell what the data packs hold.
#![no_std]

extern crate alloc;

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use orewyn::cmd::Ran;
use orewyn::data_packs;
use orewyn::events::CommandSource;
use orewyn::prelude::*;

#[orewyn::plugin]
#[derive(Default)]
struct Packs {
    /// The source of each line that waits for its result, by its tag less one.
    asked: Vec<CommandSource>,
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).trim().into()
}

#[orewyn::handlers]
impl Packs {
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
}
