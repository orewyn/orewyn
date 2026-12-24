//! The test plugin of fake blocks: a command for each change.

use orewyn::display::{DyeColor, SignSide};
use orewyn::prelude::*;

/// A wall of three blocks above the ground of the lobby.
const WALL: [[i32; 3]; 3] = [[3, 70, 3], [3, 70, 4], [3, 70, 5]];
/// A block of the ground, which a fake hides.
const GROUND: [i32; 3] = [3, 62, 3];
/// Where the sign stands.
const SIGN: [i32; 3] = [5, 70, 3];

/// Answers `fake wall`, `fake hole`, `fake sign`, `fake crack`, `fake high`,
/// `fake clear`,
/// `fake clear-all`, `fake real`, `fake away`, `fake back` and `fake boom`.
#[orewyn::plugin(id = "test:fakes")]
pub(crate) struct Fakes;

#[orewyn::handlers(id = "test:fakes")]
impl Fakes {
    /// Shows the sender a wall of stone.
    #[orewyn::command("fake wall", needs_player)]
    fn wall(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        let stone = ctx.block_state("minecraft:stone")?;
        ctx.fake_blocks(cmd.player()?, &WALL.map(|at| (at, stone)))
    }

    /// Shows the sender air instead of a block of the ground.
    #[orewyn::command("fake hole", needs_player)]
    fn hole(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        let air = ctx.block_state("minecraft:air")?;
        ctx.fake_blocks(cmd.player()?, &[(GROUND, air)])
    }

    /// Shows the sender a sign.
    #[orewyn::command("fake sign", needs_player)]
    fn sign(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        let sign = ctx.block_state("minecraft:oak_sign")?;
        let lines = [
            text!("Keep"),
            text!("out").color("gold"),
            text!(""),
            text!(""),
        ];
        let front = SignSide::new(lines).color(DyeColor::Red).glowing();
        ctx.fake_sign(cmd.player()?, SIGN, sign, &front, &SignSide::default())
    }

    /// Shows the sender cracks on the wall.
    #[orewyn::command("fake crack <stage:int>", needs_player)]
    fn crack(&mut self, ctx: &mut Ctx, cmd: &Command, stage: i32) -> Result<(), Error> {
        let stage = u8::try_from(stage).ok();
        ctx.block_crack(cmd.player()?, WALL[0], stage)
    }

    /// Tries cracks and a fake above any world, and says what was refused.
    #[orewyn::command("fake high", needs_player)]
    fn high(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        let player = cmd.player()?;
        let stone = ctx.block_state("minecraft:stone")?;
        let crack = ctx.block_crack(player, [0, 5000, 0], Some(1)).is_err();
        let block = ctx.fake_blocks(player, &[([0, 5000, 0], stone)]).is_err();
        ctx.tell(player, &format!("refused {crack} {block}"))
    }

    /// Takes the wall away, block by block.
    #[orewyn::command("fake clear", needs_player)]
    fn clear(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        ctx.clear_fake_blocks(cmd.player()?, &WALL)
    }

    /// Takes all fakes of the sender away.
    #[orewyn::command("fake clear-all", needs_player)]
    fn clear_all(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        ctx.clear_all_fake_blocks(cmd.player()?)
    }

    /// Puts dirt where the first block of the wall is, then says what the instance has
    /// at the second.
    #[orewyn::command("fake real", needs_player)]
    fn real(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        let player = cmd.player()?;
        let world = ctx.world("orewyn:lobby")?;
        let dirt = ctx.block_state("minecraft:dirt")?;
        ctx.set_blocks(world, &[(WALL[0], dirt)], false)?;
        let second = ctx.block(world, WALL[1])?;
        let name = second.map(|s| ctx.block_state_name(s)).transpose()?;
        ctx.tell(player, &format!("real {name:?}"))
    }

    /// Takes the sender far away, where the chunks of the wall are forgotten.
    #[orewyn::command("fake away", needs_player)]
    fn away(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        ctx.teleport(cmd.player()?, [1600.5, 80.0, 0.5], [0.0, 0.0])
    }

    /// Brings the sender back.
    #[orewyn::command("fake back", needs_player)]
    fn back(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        ctx.teleport(cmd.player()?, [0.5, 64.0, 0.5], [0.0, 0.0])
    }
}
