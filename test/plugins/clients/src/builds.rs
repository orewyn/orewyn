//! The test plugin of large builds: a batch over one tick's limit, a build with a filled
//! chest and a vanilla structure file with one (milestone 0.2.1).

use orewyn::blocks::BlockEntity;
use orewyn::prelude::*;
use orewyn::structure_file::Structure;

/// Saved by a structure block of vanilla 26.4.1: stone, a chest with 7 sticks and 2
/// diamonds, a position left out by a structure void, and stairs above the stone.
const CORNER: &[u8] = include_bytes!("../chest_corner.nbt");

/// The chest that the plugin builds.
const CHEST: &str = "minecraft:chest[facing=north,type=single,waterlogged=false]";

/// The network NBT of a chest with 7 sticks in its first slot.
fn contents() -> Vec<u8> {
    let mut nbt = vec![10, 8, 0, 2];
    nbt.extend(b"id");
    nbt.extend([0, 15]);
    nbt.extend(b"minecraft:chest");
    nbt.extend([9, 0, 5]);
    nbt.extend(b"Items");
    nbt.extend([10, 0, 0, 0, 1, 1, 0, 4]);
    nbt.extend(b"Slot");
    nbt.extend([0, 8, 0, 2]);
    nbt.extend(b"id");
    nbt.extend([0, 15]);
    nbt.extend(b"minecraft:stick");
    nbt.extend([3, 0, 5]);
    nbt.extend(b"count");
    nbt.extend([0, 0, 0, 7, 0, 0]);
    nbt
}

/// Builds when a player says `build`.
#[orewyn::plugin(id = "test:builds")]
#[derive(Default)]
pub(crate) struct Builds;

impl Builds {
    fn build(ctx: &mut Ctx) -> Result<String, Error> {
        let world = ctx.world("orewyn:world")?;
        let gold = ctx.block_state("minecraft:gold_block")?;
        let at: Vec<BlockPos> = (0..40_000)
            .map(|i| BlockPos::new(i % 40 - 16, 70 + i / 1600, i / 40 % 40 - 16))
            .collect();
        let many: Vec<_> = at.iter().map(|p| ([p.x, p.y, p.z], gold)).collect();
        let over = ctx.set_blocks(world, &many, false).is_err();
        ctx.fill(world, &at, gold, false)?;
        let chest = ctx.block_state(CHEST)?;
        let data = BlockEntity {
            at: [2, 63, 0].into(),
            nbt: contents(),
        };
        ctx.build(world, vec![([2, 63, 0], chest)], vec![data], false)?;
        let corner = Structure::read(CORNER).map_err(|e| Error::new(e.to_string()))?;
        // Where the structure's void position lands, to show that it keeps the block.
        ctx.set_blocks(world, &[([1, 63, 2], gold)], false)?;
        ctx.place(world, &corner, [-1, 63, 2])?;
        Ok(format!("over {over}, waiting {}", ctx.building()))
    }
}

#[orewyn::handlers(id = "test:builds")]
impl Builds {
    #[orewyn::react("orewyn:player/chat")]
    fn chat(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerChat>) {
        if r.event.message != "build" {
            return;
        }
        let line = match Self::build(ctx) {
            Ok(line) => line,
            Err(e) => format!("failed: {e}"),
        };
        let _ = ctx.tell(r.event.player, &line);
    }
}
