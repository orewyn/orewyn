//! Where an armour stand goes.

use orewyn_shared::world::behaviour::{BlockView, Pos};
use orewyn_shared::world::ticks::TickRandom;
use orewyn_shared::world::{PlacedBody, SavedPlaced};

use super::{Planned, geometry, sound, uuid};
use crate::kernel::chunks::WorldChunks;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{Face, Hand, SoundCategory, UseOnBlock};

/// The height of a stand.
const HEIGHT: f64 = 1.975;

impl State {
    /// The stand is put on the floor of its block, and falls from there onto what is below.
    ///
    /// `ponytail:` loose items do not keep it out. Upgrade path: ask the loose entities.
    pub(super) fn plan_stand(
        &self,
        player: EntityId,
        used: &UseOnBlock,
        random: &mut TickRandom,
    ) -> Result<Option<Planned>, String> {
        if used.face == Face::Down {
            return Err("an armour stand does not hang from a ceiling".to_owned());
        }
        let world = self.members.get(&player).ok_or("the player is nowhere")?;
        let chunks = self.chunks.get(world).ok_or("this world has no blocks")?;
        let replaceable = chunks
            .state(used.block)
            .and_then(|s| chunks.traits(s))
            .is_some_and(|t| t.replaceable);
        let target = if replaceable {
            used.block
        } else {
            geometry::step(used.block, used.face as u8, 1)
        };
        let [x, y, z] = target;
        let cells = [target, [x, y + 1, z]];
        let at = [f64::from(x) + 0.5, f64::from(y), f64::from(z) + 0.5];
        let open = cells
            .iter()
            .all(|&c| geometry::free(chunks, c) && !self.activity.inside(&self.members, world, c));
        if !open || occupied(chunks, at, cells) {
            return Ok(None);
        }
        let yaw = self
            .activity
            .positions
            .get(&player)
            .ok_or("the player is nowhere")?
            .yaw;
        // Towards the player, to the nearest eighth of a turn.
        let turned = yaw.rem_euclid(360.0) - 180.0;
        let yaw = ((turned + 22.5) / 45.0).floor() * 45.0;
        let entity = SavedPlaced {
            uuid: uuid(random),
            position: at.into(),
            rotation: [yaw, 0.0].into(),
            body: PlacedBody::Stand(Box::default()),
            nbt: Vec::new(),
            values: Vec::new(),
        };
        let mut sound = sound("armor_stand", SoundCategory::Block, random);
        (sound.volume, sound.pitch) = (0.75, 0.8);
        Ok(Some(Planned {
            entity,
            cells: cells.to_vec(),
            sound: Some(sound),
            from: at,
        }))
    }

    /// The stand with the `entity_data` and the custom name of its item.
    pub(super) fn stand_of_item(
        &mut self,
        player: EntityId,
        (hand, hotbar): (Hand, u8),
        stand: SavedPlaced,
    ) -> SavedPlaced {
        let held = self.held_in(player, hand, hotbar);
        let data = held.and_then(|s| s.entity_data());
        let format = self.player_settings.items.format.as_ref();
        data.zip(format)
            .and_then(|(data, format)| format.stand_with(&stand, &data.nbt))
            .unwrap_or(stand)
    }
}

/// Whether a stand, a crystal, or a frame on the floor or the ceiling, is in the way.
fn occupied(chunks: &WorldChunks, [x, y, z]: [f64; 3], cells: [Pos; 2]) -> bool {
    chunks.placed_near(cells[0]).iter().any(|p| {
        if let Some((block, face)) = p.hangs() {
            return face < 2 && cells.contains(&block.into());
        }
        let [px, py, pz] = <[f64; 3]>::from(p.position);
        // How near the middles of a stand and of the other may be, and how high the other is.
        let (near, height) = match p.body {
            PlacedBody::Crystal { .. } => {
                let size = crate::kernel::crystal::SIZE;
                (f64::midpoint(size, 0.5), HEIGHT)
            }
            PlacedBody::Cushion { .. } => (0.75, 0.25),
            _ => (0.5, HEIGHT),
        };
        (px - x).abs() < near && (pz - z).abs() < near && py - y < HEIGHT && y - py < height
    })
}
