//! The test plugins of the events of a player's changes.

use orewyn::prelude::*;

/// Says each change to the player who made it.
#[orewyn::plugin(id = "test:changes-see")]
#[derive(Default)]
pub(crate) struct SeeChanges;

#[orewyn::handlers(id = "test:changes-see")]
impl SeeChanges {
    #[orewyn::react("orewyn:player/toggle-sneak")]
    fn sneak(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerToggleSneak>) {
        let text = format!("sneak {}", r.event.sneaking);
        let _ = ctx.tell(r.event.player, &text);
    }

    #[orewyn::react("orewyn:player/toggle-sprint")]
    fn sprint(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerToggleSprint>) {
        let text = format!("sprint {}", r.event.sprinting);
        let _ = ctx.tell(r.event.player, &text);
    }

    #[orewyn::react("orewyn:player/toggle-glide")]
    fn glide(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerToggleGlide>) {
        let text = format!("glide {}", r.event.gliding);
        let _ = ctx.tell(r.event.player, &text);
    }

    #[orewyn::react("orewyn:player/toggle-flight")]
    fn flight(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerToggleFlight>) {
        let text = format!("flight {}", r.event.flying);
        let _ = ctx.tell(r.event.player, &text);
    }

    #[orewyn::react("orewyn:player/jump")]
    fn jump(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerJump>) {
        let _ = ctx.tell(r.event.player, "jump");
    }

    #[orewyn::react("orewyn:player/settings")]
    fn settings(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerSettings>) {
        let view = ctx
            .client_info(r.event.player)
            .map(|c| c.view_distance)
            .ok();
        let text = format!("settings {view:?}");
        let _ = ctx.tell(r.event.player, &text);
    }

    #[orewyn::react("orewyn:player/push")]
    fn push(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerPush>) {
        let Vec3 { x, y, z } = r.event.velocity;
        let kind = if r.event.adds { "add" } else { "set" };
        let text = format!("push {kind} {x:.2} {y:.2} {z:.2}");
        let _ = ctx.tell(r.event.player, &text);
    }

    #[orewyn::react("orewyn:player/swap-hands")]
    fn swap(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerSwapHands>) {
        let _ = ctx.tell(r.event.player, "swap");
    }

    #[orewyn::react("orewyn:player/teleport")]
    fn teleport(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerTeleport>) {
        let Vec3 { x, y, z } = r.event.position;
        let text = format!("teleport {:?} {x} {y} {z} {}", r.event.cause, r.event.world);
        let _ = ctx.tell(r.event.player, &text);
    }

    #[orewyn::react("orewyn:player/game-mode")]
    fn game_mode(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerGameMode>) {
        let PlayerGameMode {
            player,
            from,
            to,
            cause,
        } = *r.event;
        let text = format!("mode {cause:?} {} {}", from.name(), to.name());
        let _ = ctx.tell(player, &text);
    }
}

/// Says the keys that a player holds to that player, and whether a read gives the same.
#[orewyn::plugin(id = "test:changes-keys")]
#[derive(Default)]
pub(crate) struct SeeKeys;

#[orewyn::handlers(id = "test:changes-keys")]
impl SeeKeys {
    #[orewyn::react("orewyn:player/input")]
    fn input(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerInput>) {
        let event = r.event.keys;
        let read = ctx.held_keys(r.event.player) == Ok(event);
        let HeldKeys {
            forward,
            backward,
            left,
            right,
            jump,
            sneak,
            sprint,
        } = event;
        let held: String = [
            (forward, 'w'),
            (backward, 's'),
            (left, 'a'),
            (right, 'd'),
            (jump, 'j'),
            (sneak, 'n'),
            (sprint, 'r'),
        ]
        .iter()
        .filter_map(|&(on, key)| on.then_some(key))
        .collect();
        let _ = ctx.tell(r.event.player, &format!("keys [{held}] read {read}"));
    }
}

/// Refuses what can be refused, but the game mode that a world gives at the join.
#[orewyn::plugin(id = "test:changes-stop")]
#[derive(Default)]
pub(crate) struct StopChanges;

#[orewyn::handlers(id = "test:changes-stop")]
impl StopChanges {
    #[orewyn::on("orewyn:player/toggle-glide")]
    fn glide(&mut self, _: &mut Ctx, _: &PlayerToggleGlide) -> Decisions<PlayerToggleGlide> {
        Decisions::new().cancel()
    }

    #[orewyn::on("orewyn:player/toggle-flight")]
    fn flight(&mut self, _: &mut Ctx, _: &PlayerToggleFlight) -> Decisions<PlayerToggleFlight> {
        Decisions::new().cancel()
    }

    #[orewyn::on("orewyn:player/swap-hands")]
    fn swap(&mut self, _: &mut Ctx, _: &PlayerSwapHands) -> Decisions<PlayerSwapHands> {
        Decisions::new().cancel()
    }

    #[orewyn::on("orewyn:player/teleport")]
    fn teleport(&mut self, _: &mut Ctx, _: &PlayerTeleport) -> Decisions<PlayerTeleport> {
        Decisions::new().cancel()
    }

    #[orewyn::on("orewyn:player/game-mode")]
    fn game_mode(&mut self, _: &mut Ctx, ev: &PlayerGameMode) -> Decisions<PlayerGameMode> {
        match ev.cause {
            GameModeCause::World => Decisions::new(),
            _ => Decisions::new().cancel(),
        }
    }
}
