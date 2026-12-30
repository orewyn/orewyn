//! The test plugins of what a player does with entities and projectiles, one for each
//! behaviour (issue #1601).
#![no_std]

use orewyn::prelude::*;

/// Keeps every act from happening.
#[orewyn::plugin(id = "test:entity-acts-stop")]
#[derive(Default)]
struct StopActs;

#[orewyn::handlers(id = "test:entity-acts-stop")]
impl StopActs {
    #[orewyn::on("orewyn:player/leash-entity")]
    fn leash(&mut self, _: &mut Ctx, _: &PlayerLeashEntity) -> Decisions<PlayerLeashEntity> {
        Decisions::new().cancel()
    }

    #[orewyn::on("orewyn:player/unleash-entity")]
    fn unleash(&mut self, _: &mut Ctx, _: &PlayerUnleashEntity) -> Decisions<PlayerUnleashEntity> {
        Decisions::new().cancel()
    }

    #[orewyn::on("orewyn:player/shear-entity")]
    fn shear(&mut self, _: &mut Ctx, _: &PlayerShearEntity) -> Decisions<PlayerShearEntity> {
        Decisions::new().cancel()
    }

    #[orewyn::on("orewyn:player/fish")]
    fn fish(&mut self, _: &mut Ctx, _: &PlayerFish) -> Decisions<PlayerFish> {
        Decisions::new().cancel()
    }

    #[orewyn::on("orewyn:player/shoot")]
    fn shoot(&mut self, _: &mut Ctx, _: &PlayerShoot) -> Decisions<PlayerShoot> {
        Decisions::new().cancel()
    }

    #[orewyn::on("orewyn:world/projectile-hit")]
    fn hit(&mut self, _: &mut Ctx, _: &ProjectileHit) -> Decisions<ProjectileHit> {
        Decisions::new().cancel()
    }

    #[orewyn::on("orewyn:player/edit-stand")]
    fn stand(&mut self, _: &mut Ctx, _: &PlayerEditStand) -> Decisions<PlayerEditStand> {
        Decisions::new().cancel()
    }

    #[orewyn::on("orewyn:player/break-hanging")]
    fn broke(&mut self, _: &mut Ctx, _: &PlayerBreakHanging) -> Decisions<PlayerBreakHanging> {
        Decisions::new().cancel()
    }

    #[orewyn::on("orewyn:player/place-hanging")]
    fn hung(&mut self, _: &mut Ctx, _: &PlayerPlaceHanging) -> Decisions<PlayerPlaceHanging> {
        Decisions::new().cancel()
    }
}

/// What `break-entity` says about one ask: the cause, the loss and the type.
fn broken(e: &BreakEntity) -> String {
    let cause = match e.cause {
        BreakCause::Explosion => "explosion",
        BreakCause::Projectile => "projectile",
        BreakCause::Support => "support",
    };
    let loss = match e.loss {
        BreakLoss::All => "all",
        BreakLoss::Item => "item",
    };
    let by = e.player.map_or("", |_| " by a player");
    format!("{cause} {loss} {}{by}", e.target.kind)
}

/// Says what it hears, and lets it all happen.
#[orewyn::plugin(id = "test:entity-acts-see")]
#[derive(Default)]
struct SeeActs {
    /// Who hung something last, and hears what no player breaks.
    hanger: Option<PlayerHandle>,
}

#[orewyn::handlers(id = "test:entity-acts-see")]
impl SeeActs {
    #[orewyn::react("orewyn:player/leash-entity")]
    fn leash(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerLeashEntity>) {
        let to = if r.event.fence.is_some() {
            "fence"
        } else if r.event.holder.is_some() {
            "entity"
        } else {
            "hand"
        };
        let _ = ctx.tell(r.event.player, &format!("leash {to}"));
    }

    #[orewyn::react("orewyn:player/unleash-entity")]
    fn unleash(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerUnleashEntity>) {
        let _ = ctx.tell(r.event.player, "unleash");
    }

    #[orewyn::react("orewyn:player/shear-entity")]
    fn shear(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerShearEntity>) {
        let text = format!("shear {}", r.event.drops.len());
        let _ = ctx.tell(r.event.player, &text);
    }

    #[orewyn::react("orewyn:player/fish")]
    fn fish(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerFish>) {
        let e = &r.event;
        let state = match e.state {
            FishState::Cast => "cast",
            FishState::Bite => "bite",
            FishState::ReelIn => "reel",
            FishState::Miss => "miss",
        };
        let _ = ctx.tell(e.player, &format!("fish {state} {}", e.catch.len()));
    }

    #[orewyn::react("orewyn:player/shoot")]
    fn shoot(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerShoot>) {
        let e = &r.event;
        let text = format!("shoot {} {}", e.projectile, e.speed);
        let _ = ctx.tell(e.player, &text);
    }

    #[orewyn::react("orewyn:world/projectile-hit")]
    fn hit(&mut self, ctx: &mut Ctx, r: &Reaction<ProjectileHit>) {
        let what = match r.event.impact {
            Impact::Entity(_) => "entity",
            Impact::Block { .. } => "block",
        };
        if let Some(player) = r.event.shooter {
            let _ = ctx.tell(player, &format!("hit {what}"));
        }
    }

    #[orewyn::react("orewyn:player/edit-stand")]
    fn stand(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerEditStand>) {
        let action = match r.event.action {
            StandAction::Put => "put",
            StandAction::Take => "take",
            StandAction::Turn => "turn",
        };
        let text = format!("stand {action} {}", r.event.item);
        let _ = ctx.tell(r.event.player, &text);
    }

    #[orewyn::react("orewyn:player/break-hanging")]
    fn broke(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerBreakHanging>) {
        let _ = ctx.tell(r.event.player, "break-hanging");
    }

    #[orewyn::react("orewyn:world/break-entity")]
    fn unprompted(&mut self, ctx: &mut Ctx, r: &Reaction<BreakEntity>) {
        if let Some(player) = self.hanger {
            let _ = ctx.tell(player, &format!("break-entity {}", broken(&r.event)));
        }
    }

    #[orewyn::react("orewyn:player/place-hanging")]
    fn hung(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerPlaceHanging>) {
        self.hanger = Some(r.event.player);
        let text = format!("place-hanging {}", r.event.item);
        let _ = ctx.tell(r.event.player, &text);
    }
}

/// Shears and fishes up a diamond only, and shoots slowly.
#[orewyn::plugin(id = "test:entity-acts-change")]
#[derive(Default)]
struct ChangeActs;

#[orewyn::handlers(id = "test:entity-acts-change")]
impl ChangeActs {
    #[orewyn::on("orewyn:player/shear-entity")]
    fn shear(&mut self, _: &mut Ctx, e: &PlayerShearEntity) -> Decisions<PlayerShearEntity> {
        let none = Decisions::new();
        e.drops
            .iter()
            .fold(none, |d, drop| d.remove_drop(drop.clone()))
            .add_drop(BlockDrop::new("minecraft:diamond", 1))
    }

    #[orewyn::on("orewyn:player/fish")]
    fn fish(&mut self, _: &mut Ctx, e: &PlayerFish) -> Decisions<PlayerFish> {
        let none = Decisions::new();
        if e.state != FishState::ReelIn {
            return none;
        }
        e.catch
            .iter()
            .fold(none, |d, drop| d.remove_catch(drop.clone()))
            .add_catch(BlockDrop::new("minecraft:diamond", 1))
            .set_experience(7)
    }

    #[orewyn::on("orewyn:player/shoot")]
    fn shoot(&mut self, _: &mut Ctx, _: &PlayerShoot) -> Decisions<PlayerShoot> {
        Decisions::new().set_speed(100)
    }
}

/// Lets a line be cast and takes its bites away.
#[orewyn::plugin(id = "test:entity-acts-slack")]
#[derive(Default)]
struct NoBites;

#[orewyn::handlers(id = "test:entity-acts-slack")]
impl NoBites {
    #[orewyn::on("orewyn:player/fish")]
    fn fish(&mut self, _: &mut Ctx, e: &PlayerFish) -> Decisions<PlayerFish> {
        match e.state {
            FishState::Bite | FishState::ReelIn => Decisions::new().cancel(),
            FishState::Cast | FishState::Miss => Decisions::new(),
        }
    }
}

/// Lets things be set up, and keeps them as they are then.
#[orewyn::plugin(id = "test:entity-acts-keep")]
#[derive(Default)]
struct KeepActs;

#[orewyn::handlers(id = "test:entity-acts-keep")]
impl KeepActs {
    #[orewyn::on("orewyn:player/unleash-entity")]
    fn unleash(&mut self, _: &mut Ctx, _: &PlayerUnleashEntity) -> Decisions<PlayerUnleashEntity> {
        Decisions::new().cancel()
    }

    #[orewyn::on("orewyn:world/projectile-hit")]
    fn hit(&mut self, _: &mut Ctx, _: &ProjectileHit) -> Decisions<ProjectileHit> {
        Decisions::new().cancel()
    }

    #[orewyn::on("orewyn:player/edit-stand")]
    fn stand(&mut self, _: &mut Ctx, e: &PlayerEditStand) -> Decisions<PlayerEditStand> {
        match e.action {
            StandAction::Put => Decisions::new(),
            StandAction::Take | StandAction::Turn => Decisions::new().cancel(),
        }
    }

    #[orewyn::on("orewyn:player/break-hanging")]
    fn broke(&mut self, _: &mut Ctx, _: &PlayerBreakHanging) -> Decisions<PlayerBreakHanging> {
        Decisions::new().cancel()
    }
}

/// Keeps what `break-entity` asks about, and says so. What lost its support it keeps once.
#[orewyn::plugin(id = "test:entity-acts-guard")]
#[derive(Default)]
struct GuardActs {
    /// Who hung something last, and hears what was kept.
    hanger: Option<PlayerHandle>,
    /// What it has yet to say, as a decision tells nobody anything, and to whom if a player
    /// caused it.
    said: Vec<(Option<PlayerHandle>, String)>,
    /// The hanging entities that it kept from a fall.
    fallen: Vec<orewyn::Uuid>,
}

#[orewyn::handlers(id = "test:entity-acts-guard")]
impl GuardActs {
    #[orewyn::react("orewyn:player/place-hanging")]
    fn hung(&mut self, _: &mut Ctx, r: &Reaction<PlayerPlaceHanging>) {
        self.hanger = Some(r.event.player);
    }

    #[orewyn::tick]
    fn say(&mut self, ctx: &mut Ctx) {
        for (by, line) in core::mem::take(&mut self.said) {
            if let Some(player) = by.or(self.hanger) {
                let _ = ctx.tell(player, &line);
            }
        }
    }

    #[orewyn::on("orewyn:world/break-entity")]
    fn unprompted(&mut self, _: &mut Ctx, e: &BreakEntity) -> Decisions<BreakEntity> {
        let fall = e.cause == BreakCause::Support;
        if fall && self.fallen.contains(&e.target.uuid) {
            return Decisions::new();
        }
        if fall {
            self.fallen.push(e.target.uuid);
        }
        self.said.push((e.player, format!("kept {}", broken(e))));
        Decisions::new().cancel()
    }
}

orewyn::export!(StopActs, SeeActs, ChangeActs, NoBites, KeepActs, GuardActs);
