//! A Riptide trident carries its thrower along. The client moves itself; the instance
//! shows the spin and hurts whom the spinning player flies into.

use crate::kernel::melee::Projectile;
use crate::kernel::region::Position;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::SoundCategory;

/// Ticks that a spin lasts, and the damage that it does.
const SPIN_TICKS: u64 = 20;
const SPIN_DAMAGE: f32 = 8.0;

impl State {
    /// The player of a Riptide trident of `level` starts to spin.
    pub(super) fn start_spin(&mut self, player: EntityId, level: u8) {
        self.projectiles
            .spins
            .insert(player, self.tick + SPIN_TICKS);
        self.body(player).stance.spinning = true;
        self.resend_stance(player);
        let Some(at) = self.activity.positions.get(&player).map(Position::block) else {
            return;
        };
        if let Some(world) = self.members.get(&player).cloned() {
            let name = format!("item.trident.riptide_{}", level.clamp(1, 3));
            self.sound_near(&world, at, &name, SoundCategory::Player, (1.0, 1.0));
        }
    }

    /// Hurts the first player that each spinning one touches, which ends the spin.
    pub(super) fn tick_spins(&mut self) {
        let spins: Vec<(EntityId, u64)> = self
            .projectiles
            .spins
            .iter()
            .map(|(&p, &until)| (p, until))
            .collect();
        for (player, until) in spins {
            let met = self.spun_into(player);
            if let Some((target, way)) = met {
                let hit = Projectile {
                    attacker: Some(player),
                    direct: None,
                    velocity: way,
                    kind: "player_attack",
                    amount: SPIN_DAMAGE,
                    knocks_back: false,
                    shove: None,
                };
                self.projectile_hit(target, &hit);
            }
            if met.is_some() || self.tick >= until || self.deaths.is_dead(player) {
                self.projectiles.spins.remove(&player);
                self.body(player).stance.spinning = false;
                self.resend_stance(player);
            }
        }
    }

    /// The player that `spinner` touches, with the way to it.
    fn spun_into(&self, spinner: EntityId) -> Option<(EntityId, [f64; 3])> {
        let world = self.members.get(&spinner)?;
        let own = self.player_box(world, spinner)?;
        let from = self.activity.positions.get(&spinner)?.block();
        self.players.values().find_map(|&other| {
            let body = self.player_box(world, other).filter(|_| other != spinner)?;
            let to = self.activity.positions.get(&other)?.block();
            own.intersects(&body)
                .then(|| (other, std::array::from_fn(|a| to[a] - from[a])))
        })
    }
}
