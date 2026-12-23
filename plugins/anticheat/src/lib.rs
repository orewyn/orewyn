//! The orewyn anti-cheat: one plugin, `anticheat:core`
//! ([ADR 0470](../../../docs/adr/0470-a-self-learning-anti-cheat.md)). Each
//! feature is a module of plain code with its joining to the host, and a
//! setting turns it off:
//!
//! - [`gate`] refuses the logins of bot attacks (`gate`).
//! - [`client`] reads what each client said in configuration (`client`).
//! - [`movement`] judges each move and each tick (`movement`).
//!
//! This file only joins the features to the events of the host.
#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

pub mod client;
pub mod gate;
pub mod movement;

use orewyn::prelude::*;

/// Which features run. A feature is on unless a setting turns it off.
#[derive(Clone, Copy)]
struct Features {
    gate: bool,
    client: bool,
    movement: bool,
}

impl Features {
    fn read(ctx: &Ctx) -> Self {
        let on = |name| ctx.setting_as(name).unwrap_or(true);
        Self {
            gate: on("gate"),
            client: on("client"),
            movement: on("movement"),
        }
    }
}

/// The state of the features that keep some in memory.
#[orewyn::plugin(id = "anticheat:core")]
#[derive(Default)]
struct AntiCheat {
    /// Read once: a restart applies a changed setting, and every move asks.
    features: Option<Features>,
    gate: gate::rules::Gate,
    movement: movement::Movement,
}

#[orewyn::handlers(id = "anticheat:core")]
impl AntiCheat {
    fn features(&mut self, ctx: &Ctx) -> Features {
        *self.features.get_or_insert_with(|| Features::read(ctx))
    }

    #[orewyn::on("orewyn:player/login")]
    fn login(&mut self, ctx: &mut Ctx, ev: &PlayerLogin) -> Decisions<PlayerLogin> {
        if self.features(ctx).gate {
            gate::decide(&mut self.gate, ctx, ev)
        } else {
            Decisions::new()
        }
    }

    /// Refuses a move that the vanilla client cannot make.
    #[orewyn::on("orewyn:player/move")]
    fn judge(&mut self, ctx: &mut Ctx, m: &PlayerMove) -> Decisions<PlayerMove> {
        if self.features(ctx).movement && self.movement.watch.refuses(ctx, m) {
            Decisions::new().cancel()
        } else {
            Decisions::new()
        }
    }

    /// The host runs the reactions of a tick before its tick systems.
    #[orewyn::react("orewyn:player/move")]
    fn moved(&mut self, _: &mut Ctx, r: &Reaction<PlayerMove>) {
        self.movement.moved.insert(r.event.player);
    }

    #[orewyn::tick]
    fn tick(&mut self, ctx: &mut Ctx) {
        let features = self.features(ctx);
        if features.client {
            client::check(ctx);
        }
        if features.movement {
            self.movement.tick(ctx);
        } else {
            self.movement.moved.clear();
        }
    }
}
