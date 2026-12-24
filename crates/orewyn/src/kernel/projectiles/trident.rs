//! Throwing a trident and what it does to what it meets, as vanilla's `TridentItem` and
//! `ThrownTrident`. Riptide, loyalty and channeling are enchantments, which are not built.

use super::bow::Draw;
use super::launch::Launch;
use super::{Arrow, Shot, Thrown};
use crate::kernel::melee::Projectile;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::statistics::StatType;
use crate::model::{GameMode, SoundCategory};

/// The least ticks of a draw that throws, and the speed of the throw.
const LEAST_TICKS: u64 = 10;
const SPEED: f64 = 2.5;
const DAMAGE: f32 = 8.0;

impl State {
    pub(super) fn release_trident(
        &mut self,
        player: EntityId,
        draw: Draw,
        ticks: u64,
        look: [f32; 2],
    ) {
        if ticks < LEAST_TICKS {
            return;
        }
        let endless = self.game_mode(player) == GameMode::Creative;
        let Some(mut item) = self.held_in(player, draw.hand, draw.hotbar) else {
            return;
        };
        // A creative player keeps its trident, and the thrown one gives nobody a trident.
        let item = (!endless).then(|| {
            item.damage += 1;
            item.count = 1;
            item
        });
        let launch = Launch {
            kind: Thrown::Trident,
            look,
            turn: 0.0,
            inherits: true,
            speed: SPEED,
            metadata: Vec::new(),
            arrow: Some(Arrow {
                item,
                critical: false,
                stuck_for: 0,
                shakes: 0,
                spent: false,
                crossbow: false,
                enchanted: super::Enchanted::default(),
            }),
            sound: (1.0, |_| 1.0, SoundCategory::Player),
        };
        if self.launch(player, launch).is_none() {
            return;
        }
        self.count(player, StatType::Used, "minecraft:trident", 1);
        if !endless {
            let _ = self.inventory(player).use_one_of(draw.hand, draw.hotbar);
            self.show_window(player);
        }
    }

    /// The trident met a player or a mob: it hurts a player and drops off either.
    pub(super) fn trident_hit(
        &mut self,
        id: EntityId,
        world: &str,
        mut shot: Box<Shot>,
        target: EntityId,
    ) {
        let at = shot.flight.position;
        self.sound_near(
            world,
            at,
            "item.trident.hit",
            SoundCategory::Neutral,
            (1.0, 1.0),
        );
        // ponytail: a mob takes no damage, until mobs have health (issue 207).
        if self.members.contains_key(&target) {
            let hit = Projectile {
                attacker: shot.owner,
                // The flight has turned back already.
                velocity: shot.flight.velocity.map(|v| -v),
                kind: "trident",
                amount: DAMAGE,
                knocks_back: false,
                shove: None,
            };
            self.projectile_hit(target, &hit);
        }
        if let Some(arrow) = &mut shot.arrow {
            arrow.spent = true;
        }
        self.keep_shot(id, shot);
    }
}
