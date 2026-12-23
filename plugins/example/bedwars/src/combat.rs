//! Swings, hits and falls.

use orewyn::satchel::cooldowns::Cooldowns;
use orewyn::prelude::*;

use crate::game::{Life, Match, Phase};
use crate::map;
use crate::rules::{self, REACH, SWING_COOLDOWN};

impl Match {
    /// The nearest living enemy that the player looks at, within reach.
    fn target(&self, player: PlayerHandle) -> Option<PlayerHandle> {
        let me = self.fighters.get(&player)?;
        if self.phase != Phase::Playing || me.life != Life::Alive {
            return None;
        }
        let [x, y, z] = me.position;
        let eye = [x, y + 1.62, z];
        self.fighters
            .iter()
            .filter(|(_, f)| f.team != me.team && f.life == Life::Alive)
            .filter_map(|(p, f)| Some((*p, rules::aim(eye, me.rotation, f.position)?)))
            .filter(|(_, distance)| *distance <= REACH)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(p, _)| p)
    }

    pub fn swing(
        &mut self,
        ctx: &mut Ctx,
        swings: &mut Cooldowns<PlayerHandle>,
        player: PlayerHandle,
    ) {
        let Some(victim) = self.target(player) else {
            return;
        };
        if swings.try_use(player, ctx.tick(), SWING_COOLDOWN).is_err() {
            return;
        }
        let Some(attacker) = self.fighters.get(&player).map(|f| f.purse) else {
            return;
        };
        let Some(f) = self.fighters.get_mut(&victim) else {
            return;
        };
        f.health = f.health.saturating_sub(rules::damage(attacker, f.purse));
        let left = f.health;
        let [x, y, z] = f.position;
        let _ = ctx.particle(player, "crit", [x, y + 1.0, z], [0.3; 3], 8);
        let _ = ctx.action_bar(victim, &text!("Health {left}").color("red"));
        let _ = ctx.action_bar(player, &text!("Hit: {left} health left"));
        if left == 0 {
            self.kill(ctx, victim);
        }
    }

    pub fn moved(&mut self, ctx: &mut Ctx, ev: &PlayerMove) {
        let Some(f) = self.fighters.get_mut(&ev.player) else {
            return;
        };
        f.rotation = ev.rotation.unwrap_or(f.rotation);
        let Some(position) = ev.position else {
            return;
        };
        f.position = position;
        if position[1] >= map::VOID || f.life != Life::Alive {
            return;
        }
        if self.phase == Phase::Playing {
            self.kill(ctx, ev.player);
        } else {
            self.put(ctx, ev.player, map::WAITING);
        }
    }
}
