//! `/listen` spawns an armour stand and listens in a block, in the stand's head and far
//! away, and tells whoever asked what each hears; `/deaf` takes the block's listener away,
//! `/dull` makes the two near ones such that sneaking past them earns nothing, and `/warped`
//! shows the teleport particles of whoever asks and emits their teleport.
#![no_std]

use orewyn::prelude::*;
use orewyn::vibrations::{Emitted, Heard, Listener, Vibration};

#[orewyn::plugin]
#[derive(Default)]
struct Vibrations {
    /// Who asked to listen.
    asker: Option<PlayerHandle>,
}

#[orewyn::handlers]
impl Vibrations {
    #[orewyn::command("listen")]
    fn listen(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        let world = ctx.world("orewyn:world")?;
        self.asker = Some(cmd.player()?);
        ctx.spawn_entity(world, 7, "armor_stand", [0.5, 63.0, 12.5], [0.0; 2])?;
        ctx.set_listeners(
            world,
            &[
                Listener::block(1, BlockPos::new(7, 63, 0)),
                Listener::mob(2, 7),
                Listener::block(3, BlockPos::new(40, 63, 0)),
            ],
        )
    }

    #[orewyn::command("dull")]
    fn dull(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        let world = ctx.world("orewyn:world")?;
        ctx.set_listeners(
            world,
            &[
                Listener::block(1, BlockPos::new(7, 63, 0)).unavoidable(),
                Listener::mob(2, 7).unavoidable(),
            ],
        )?;
        ctx.tell(cmd.player()?, "dull")
    }

    #[orewyn::command("deaf")]
    fn deaf(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        ctx.remove_listeners(&[1])?;
        ctx.tell(cmd.player()?, "deaf")
    }

    #[orewyn::command("warped")]
    fn warped(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        let world = ctx.world("orewyn:world")?;
        let player = cmd.player()?;
        ctx.show_teleport_particles(player)?;
        let named = ctx.player_named("Ann")?;
        let teleport = Emitted {
            vibration: Vibration::Teleport,
            position: Vec3::new(0.5, 63.0, 0.5),
            by: named.map(|p| p.uuid.0),
        };
        ctx.raise_vibrations(world, &[teleport])
    }

    #[orewyn::heard]
    fn heard(&mut self, ctx: &mut Ctx, heard: &[Heard]) -> Result<(), Error> {
        let Some(asker) = self.asker else {
            return Ok(());
        };
        for h in heard {
            let cause = h.cause.as_ref().map_or("nobody", |c| c.kind.as_str());
            let text = format!(
                "heard {} {:?} {} from {:.0} by {cause}",
                h.listener,
                h.vibration,
                h.vibration.frequency(),
                h.distance,
            );
            ctx.tell(asker, &text)?;
        }
        Ok(())
    }
}
