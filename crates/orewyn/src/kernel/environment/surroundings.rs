//! The blocks around the body and the eyes of a player.

use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::physics::Aabb;

use crate::model::EquipmentSlot;

use crate::kernel::combat::Surroundings;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

mod cells;

pub(crate) use cells::Cells;

/// The width of a player.
pub(super) const WIDTH: f64 = 0.6;
/// What vanilla shrinks a box by before it looks for the blocks in it.
pub(super) const DEFLATE: f64 = 1.0e-3;
/// How far under the world the void starts to hurt.
const VOID_DEPTH: f64 = 64.0;
/// Vanilla's eye heights: standing, sneaking, swimming or gliding.
const EYES: [f64; 3] = [1.62, 1.27, 0.4];

const ARMOR: [EquipmentSlot; 4] = [
    EquipmentSlot::Feet,
    EquipmentSlot::Legs,
    EquipmentSlot::Chest,
    EquipmentSlot::Head,
];

#[allow(
    clippy::cast_possible_truncation,
    reason = "a block coordinate; saturates"
)]
pub(super) fn floor(v: f64) -> i32 {
    v.floor() as i32
}

/// The cells that a box reaches into.
pub(super) fn cells(b: Aabb) -> impl Iterator<Item = Pos> {
    let [x0, y0, z0] = b.min.map(floor);
    let [x1, y1, z1] = b.max.map(floor);
    (x0..=x1).flat_map(move |x| (y0..=y1).flat_map(move |y| (z0..=z1).map(move |z| [x, y, z])))
}

impl State {
    /// The blocks of the world of a player.
    pub(crate) fn cells_of(&self, player: EntityId) -> Option<Cells<'_>> {
        let chunks = self.chunks.get(self.members.get(&player)?)?;
        let registry = chunks.registry()?;
        Some(Cells { chunks, registry })
    }

    /// What the body of a player is in; the eyes and the armour are left out.
    pub(super) fn in_blocks(&self, player: EntityId) -> Option<Surroundings> {
        let p = self.activity.positions.get(&player)?;
        let height = self.player_height(player);
        Some(
            self.cells_of(player)?
                .around([p.x, p.y, p.z], WIDTH, height),
        )
    }

    /// Whether a player's eyes are under water.
    pub(crate) fn eyes_in_water(&self, player: EntityId) -> bool {
        self.surroundings(player).is_some_and(|s| s.eyes_in_water)
    }

    /// Whether any of a player's body is in water.
    pub(crate) fn body_in_water(&self, player: EntityId) -> bool {
        self.in_blocks(player).is_some_and(|s| s.water)
    }

    /// Whether a player is in water or in rain: vanilla's `isInWaterOrRain`.
    pub(crate) fn in_water_or_rain(&self, player: EntityId) -> bool {
        self.surroundings(player).is_some_and(|s| s.water || s.rain)
    }

    /// What is around a player now; `None` without a position or a world of blocks.
    pub(super) fn surroundings(&self, player: EntityId) -> Option<Surroundings> {
        let mut at = self.in_blocks(player)?;
        let p = self.activity.positions.get(&player)?;
        let cells_of = self.cells_of(player)?;
        let stance = self
            .bodies
            .get(&player)
            .map(|b| b.stance)
            .unwrap_or_default();
        let pose = if stance.gliding || stance.swimming {
            2
        } else {
            usize::from(stance.sneaking)
        };
        let eye = p.y + EYES.get(pose).copied().unwrap_or(EYES[0]);
        let feet = [p.x, p.y, p.z];
        cells_of.above(&mut at, feet, [WIDTH, self.player_height(player), eye]);
        self.heat_underfoot(player, &mut at);
        // Only the cold asks about the armour.
        at.warm = at.powder_snow
            && ARMOR.iter().any(|&slot| {
                let worn = self.item_in(player, slot);
                worn.is_some_and(|name| name.starts_with("minecraft:leather_"))
            });
        Some(at)
    }
}
