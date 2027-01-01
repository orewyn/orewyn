//! The test plugin of the sounds of `host:display`.

use orewyn::prelude::*;

use crate::joined;

/// Ticks after the join at which the player sees the NPC.
const LATER: u64 = 10;

/// `test:sounds`: plays a vanilla sound and one of a resource pack to each
/// player who joins, is refused a few calls, and 10 ticks later plays a sound
/// from an NPC and asks for more sounds than one tick takes.
#[orewyn::plugin(id = "test:sounds")]
#[derive(Default)]
pub struct Sounds {
    waiting: Option<(PlayerHandle, u64)>,
}

fn refuse(ctx: &mut Ctx, player: PlayerHandle, sound: &Sound) {
    if let Err(e) = ctx.play_sound(player, sound, [0.0, 64.0, 0.0]) {
        let _ = ctx.tell(player, &format!("refused: {e}"));
    }
}

#[orewyn::handlers(id = "test:sounds")]
impl Sounds {
    #[orewyn::on_world("orewyn:world/player-entered")]
    fn entered(&mut self, ctx: &mut Ctx, event: &WorldEvent) {
        if !joined(event) {
            return;
        }
        let p = event.player;
        let vanilla = Sound::new("block.note_block.pling")
            .category(SoundCategory::Record)
            .volume(2.0)
            .pitch(0.5)
            .seed(7);
        let _ = ctx.play_sound(p, &vanilla, [1.5, 65.0, 2.5]);
        let pack = Sound::new("mypack:jingle/win").category(SoundCategory::Ui);
        let _ = ctx.play_sound_from(p, p, &pack);
        let _ = ctx.stop_sound(p, Some("mypack:jingle/win"), None);
        let _ = ctx.stop_sound(p, None, Some(SoundCategory::Music));
        refuse(ctx, p, &Sound::new(&"a".repeat(257)));
        refuse(ctx, p, &Sound::new("No Such Sound"));
        refuse(ctx, p, &Sound::new("ui.button.click").volume(1001.0));
        let npc = Npc::new("Bard", Vec3::new(2.5, 64.0, 0.5));
        if let Ok(world) = ctx.world(&event.world)
            && ctx.spawn_npc(world, 1, &npc).is_ok()
        {
            self.waiting = Some((p, ctx.tick()));
        }
    }

    /// A level event and a sound at a place, as for a use that the caller's client has
    /// predicted.
    #[orewyn::command("predicted", needs_player)]
    fn predicted(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        let me = cmd.player()?;
        let world = ctx.world_of(me)?;
        let wax = Sound::new("item.honeycomb.wax_on").category(SoundCategory::Block);
        ctx.play_level_event_except(world, [2, 63, 2], 3003, 0, me)?;
        ctx.play_sound_at_except(world, &wax, [2.5, 63.5, 2.5], me)?;
        ctx.tell(me, "predicted")
    }

    /// The others no longer see the caller.
    #[orewyn::command("unseen", needs_player)]
    fn unseen(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        let me = cmd.player()?;
        for other in ctx.online_players()?.into_iter().filter(|&p| p != me) {
            ctx.hide_player(other, me, false)?;
        }
        ctx.tell(me, "unseen")
    }

    #[orewyn::tick]
    fn run(&mut self, ctx: &mut Ctx) {
        let Some((p, at)) = self.waiting else {
            return;
        };
        if ctx.tick() < at + LATER {
            return;
        }
        self.waiting = None;
        let _ = ctx.play_sound_from_npc(p, 1, &Sound::new("entity.villager.yes"));
        let _ = ctx.play_sound_from_npc(p, 2, &Sound::new("entity.villager.no"));
        // Two calls of this tick are used; the host takes 30 more.
        let mut taken = 2;
        let refused = loop {
            if let Err(e) = ctx.stop_sound(p, None, None) {
                break format!("{taken}: {e}");
            }
            taken += 1;
        };
        let _ = ctx.tell(p, &refused);
    }
}
