//! Drawing a bow and letting go, as vanilla's `BowItem`.

use orewyn_shared::world::ticks::TickRandom;

use super::launch::{Launch, narrow, unit};
use super::{Arrow, Thrown};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::statistics::StatType;
use crate::model::{GameMode, Hand, MetadataValue, SoundCategory};

/// The metadata index and the bit of the flag of an arrow that does more damage.
pub(super) const FLAGS: u8 = 8;
const CRITICAL: i8 = 1;
/// Ticks of a full draw, and the speed of an arrow of one.
const FULL_DRAW: f32 = 20.0;
const FULL_SPEED: f64 = 3.0;
/// The least draw that shoots.
const LEAST: f32 = 0.1;

/// A bow that a player is drawing.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Draw {
    since: u64,
    hand: Hand,
    hotbar: u8,
}

/// Vanilla's power of a draw of `ticks`.
fn power(ticks: u64) -> f32 {
    let part = f32::from(u8::try_from(ticks.min(100)).unwrap_or(100)) / FULL_DRAW;
    (part.mul_add(part, part * 2.0) / 3.0).min(1.0)
}

impl State {
    /// The player uses a bow: the draw starts, if there is an arrow to shoot.
    pub(super) fn draw_bow(&mut self, player: EntityId, hand: Hand, hotbar: u8, look: [f32; 2]) {
        // Vanilla takes the look of the use as the look of the player.
        if let Some(at) = self.parts.positions.get_mut(&player) {
            [at.yaw, at.pitch] = look;
        }
        let mode = self.game_mode(player);
        let armed = self.inventory(player).arrow_slot().is_some() || mode == GameMode::Creative;
        if armed && mode != GameMode::Spectator {
            let draw = Draw {
                since: self.tick,
                hand,
                hotbar,
            };
            self.projectiles.draws.insert(player, draw);
        }
    }

    /// The player lets go of what it uses: a shield goes down, a drawn bow shoots.
    pub(crate) fn release_item(&mut self, player: EntityId) {
        self.lower_shield(player);
        self.release_bow(player);
        self.release_food(player);
    }

    fn release_bow(&mut self, player: EntityId) {
        let Some(draw) = self.projectiles.draws.remove(&player) else {
            return;
        };
        let held = self.held_in(player, draw.hand, draw.hotbar);
        let same_slot = draw.hand == Hand::Off || self.inventory(player).selected == draw.hotbar;
        let bow = held.is_some_and(|s| s.kind.name == "minecraft:bow");
        let power = power(self.tick.saturating_sub(draw.since));
        let Some(look) = self.parts.positions.get(&player).map(|p| [p.yaw, p.pitch]) else {
            return;
        };
        if !bow || !same_slot || power < LEAST || self.deaths.is_dead(player) {
            return;
        }
        let mode = self.game_mode(player);
        let slot = self.inventory(player).arrow_slot();
        let endless = mode == GameMode::Creative;
        // A creative player keeps its arrows, and the shot one gives nobody an arrow.
        let item = match slot {
            Some(at) if !endless => self.inventory(player).take_one(at),
            _ if endless => None,
            _ => return,
        };
        let critical = power >= 1.0;
        let flags = if critical { CRITICAL } else { 0 };
        let launch = Launch {
            kind: Thrown::Arrow,
            look,
            speed: f64::from(power) * FULL_SPEED,
            metadata: vec![(FLAGS, MetadataValue::Byte(flags))],
            arrow: Some(Arrow {
                item,
                critical,
                stuck_for: 0,
                shakes: 0,
            }),
            sound: (1.0, shot_pitch, SoundCategory::Player),
        };
        if self.launch(player, launch).is_none() {
            return;
        }
        self.count(player, StatType::Used, "minecraft:bow", 1);
        if !endless {
            if draw.hand == Hand::Main {
                let broke = self.inventory(player).wear(draw.hotbar, 1);
                self.count_broken(player, broke);
            }
            self.show_window(player);
        }
    }
}

/// Vanilla's pitch of a shot, without the part that grows with the draw.
fn shot_pitch(random: &mut TickRandom) -> f32 {
    1.0 / (narrow(unit(random)) * 0.4 + 1.2) + 0.5
}
