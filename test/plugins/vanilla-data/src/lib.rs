//! The test plugin of `host:vanilla-data`: it says what it reads in a call and in a job.
#![no_std]

extern crate alloc;

use alloc::string::String;
use alloc::vec::Vec;

use orewyn::prelude::*;
use orewyn::vanilla_data;

const TABLE: &str = "data/minecraft/loot_table/blocks/stone.json";
/// A tag of a registry that no client gets.
const STRUCTURE_TAG: &str = "data/minecraft/tags/worldgen/structure/village.json";

#[orewyn::plugin(id = "test:vanilla-data")]
#[derive(Default)]
struct VanillaData {
    /// The open jobs and who asked for each.
    open: Vec<(Ticket, PlayerHandle)>,
}

/// The size of the loot table of stone, whether its bytes name cobblestone, and whether a
/// structure tag is there.
fn stone() -> Result<String, Error> {
    let bytes = vanilla_data::read(TABLE)?;
    let whole = vanilla_data::size(TABLE)? == bytes.len() as u64;
    let cobble = String::from_utf8_lossy(&bytes).contains("minecraft:cobblestone");
    let listed = vanilla_data::list("data/minecraft/loot_table/blocks")?
        .iter()
        .any(|name| name == "stone.json");
    let tag = vanilla_data::size(STRUCTURE_TAG).is_ok();
    Ok(format!(
        "whole={whole} cobblestone={cobble} listed={listed} structure_tag={tag}"
    ))
}

#[orewyn::handlers(id = "test:vanilla-data")]
impl VanillaData {
    #[orewyn::command("vanilla <what:read|job|escape|report|registry>", needs_player)]
    fn run(&mut self, ctx: &mut Ctx, cmd: &Command, what: &str) -> Result<(), Error> {
        let player = cmd.player()?;
        let said = match what {
            "job" => {
                self.open.push((ctx.start_job(b"stone")?, player));
                return Ok(());
            }
            "escape" => match vanilla_data::read("../NOTICE") {
                Ok(_) => "read outside".into(),
                Err(e) => String::from(e.message()),
            },
            // The largest report, some MiB, in one call and under its deadline.
            "report" => {
                let path = "reports/blocks.json";
                let bytes = vanilla_data::read(path)?;
                let whole = vanilla_data::size(path)? == bytes.len() as u64;
                format!("whole={whole}")
            }
            // The registry that the host packs, told by its size and one state.
            "registry" => {
                let blocks = vanilla_data::block_registry()?;
                let states = blocks.state_count();
                let last = blocks.state_string(u32::try_from(states).unwrap_or(0) - 1);
                format!("states={states} last={}", last.unwrap_or_default())
            }
            _ => stone()?,
        };
        ctx.tell(player, &said)
    }

    #[orewyn::job]
    fn work(&mut self, _ctx: &mut Ctx, _input: &[u8]) -> Result<Vec<u8>, Error> {
        Ok(stone()?.into_bytes())
    }

    #[orewyn::job_done]
    fn done(&mut self, ctx: &mut Ctx, done: &Answer<Vec<u8>>) {
        let Some(at) = self.open.iter().position(|(t, _)| *t == done.ticket) else {
            return;
        };
        let (_, player) = self.open.remove(at);
        let said = match &done.result {
            Ok(result) => format!("job: {}", String::from_utf8_lossy(result)),
            Err(e) => format!("job failed: {}", e.message()),
        };
        let _ = ctx.tell(player, &said);
    }
}
