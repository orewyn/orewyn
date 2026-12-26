//! Putting a boat into the world with its item (`BoatItem.use`).

use orewyn_shared::world::BoatKind;
use orewyn_shared::world::physics::Aabb;
use orewyn_shared::world::rays::{Blocks, Fluids, Shape};

use super::float::Sea;
use super::{Boat, HEIGHT, WIDTH};
use crate::kernel::inventory::OFF_HAND;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::statistics::StatType;
use crate::model::{GameMode, Hand};

const EYES: f64 = 1.62;

impl State {
    /// Uses the boat item in `hand` on what the player looks at. Returns whether the hand
    /// holds a boat.
    pub(crate) fn place_boat(
        &mut self,
        player: EntityId,
        hand: Hand,
        hotbar: u8,
        [yaw, pitch]: [f32; 2],
    ) -> bool {
        let slot = match hand {
            Hand::Main => 36 + usize::from(hotbar),
            Hand::Off => OFF_HAND,
        };
        let held = self
            .inventory(player)
            .own
            .get(slot)
            .and_then(Option::as_ref);
        let Some((item, kind)) =
            held.and_then(|s| Some((s.kind.name.clone(), BoatKind::of(&s.kind.name)?)))
        else {
            return false;
        };
        if self.game_mode(player) != GameMode::Spectator
            && self.set_boat(player, kind, [yaw, pitch])
        {
            self.swing(player, hand);
            self.count(player, StatType::Used, &item, 1);
            if self.game_mode(player) != GameMode::Creative {
                if let Some(held) = self.inventory(player).own.get_mut(slot) {
                    *held = held.take().and_then(|s| s.with_count(s.count - 1));
                }
                self.show_window(player);
            }
        }
        true
    }

    /// Sets a boat where the player looks, if there is a block or water within reach and
    /// room for it.
    fn set_boat(&mut self, player: EntityId, kind: BoatKind, [yaw, pitch]: [f32; 2]) -> bool {
        let reach = match self.game_mode(player) {
            GameMode::Creative => 5.0,
            _ => 4.5,
        };
        let (Some(world), Some(at)) = (
            self.members.get(&player).cloned(),
            self.activity.positions.get(&player).copied(),
        ) else {
            return false;
        };
        let Some(chunks) = self.chunks.get_mut(&world) else {
            return false;
        };
        let Some(physics) = chunks.providers.physics.clone() else {
            return false;
        };
        let eyes = [at.x, at.y + EYES, at.z];
        let (yaw_r, pitch_r) = (f64::from(yaw).to_radians(), f64::from(pitch).to_radians());
        let along = [
            -yaw_r.sin() * pitch_r.cos(),
            -pitch_r.sin(),
            yaw_r.cos() * pitch_r.cos(),
        ];
        let end = std::array::from_fn(|a| eyes[a] + along[a] * reach);
        let what = Blocks {
            shape: Shape::Outline,
            fluids: Fluids::Any,
            through: Vec::new(),
        };
        let sea = Sea {
            chunks,
            physics: &*physics,
        };
        let Some(hit) = physics.trace(&sea, eyes, end, &what) else {
            return false;
        };
        if !physics.is_free(&sea, Aabb::of_entity(hit.point, WIDTH, HEIGHT)) {
            return false;
        }
        let number = chunks.boats.add(Boat::at(kind, hit.point, yaw));
        chunks.touch(crate::kernel::vehicle::chunk_at(hit.point));
        tracing::debug!("placed boat {number} at {:?}", hit.point);
        true
    }
}
