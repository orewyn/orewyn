//! Putting a boat into the world with its item.

use orewyn_shared::world::BoatKind;
use orewyn_shared::world::physics::Aabb;
use orewyn_shared::world::rays::{Blocks, Fluids, Shape};

use super::float::Sea;
use super::{Boat, HEIGHT, WIDTH};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::item::CustomName;
use crate::model::{GameMode, Hand};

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
        let held = self.inventory(player).in_hand(hand, hotbar);
        let Some((item, kind, name)) = held.and_then(|s| {
            let kind = BoatKind::of(&s.kind.name)?;
            Some((s.kind.name.clone(), kind, s.custom_name()))
        }) else {
            return false;
        };
        if self.game_mode(player) != GameMode::Spectator
            && self.set_boat(player, kind, name.as_ref(), [yaw, pitch])
        {
            self.swing(player, hand);
            self.used(player, &item);
            if self.game_mode(player) != GameMode::Creative {
                self.inventory(player).use_one_of(hand, hotbar);
                self.show_window(player);
            }
        }
        true
    }

    /// Sets a boat where the player looks, if there is a block or water within reach and
    /// room for it.
    fn set_boat(
        &mut self,
        player: EntityId,
        kind: BoatKind,
        name: Option<&CustomName>,
        [yaw, pitch]: [f32; 2],
    ) -> bool {
        let Some((eyes, end)) = self.sight(player, [yaw, pitch]) else {
            return false;
        };
        let Some(world) = self.members.get(&player).cloned() else {
            return false;
        };
        let Some(chunks) = self.chunks.get_mut(&world) else {
            return false;
        };
        let Some(physics) = chunks.providers.physics.clone() else {
            return false;
        };
        let what = Blocks {
            shape: Shape::Outline,
            fluids: Fluids::Any,
            through: Vec::new(),
        };
        let sea = Sea {
            chunks,
            physics: &*physics,
        };
        let Some(hit) = physics.trace(&sea, eyes.into(), end.into(), &what) else {
            return false;
        };
        let point = <[f64; 3]>::from(hit.point);
        if !physics.is_free(&sea, Aabb::of_entity(point.into(), WIDTH, HEIGHT)) {
            return false;
        }
        let number = chunks.boats.add(Boat::at(kind, point, yaw).with_name(name));
        chunks.touch(crate::kernel::vehicle::chunk_at(point));
        tracing::debug!("placed boat {number} at {point:?}");
        true
    }
}
