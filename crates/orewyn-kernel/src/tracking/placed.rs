//! What tracking shows of the placed entities of the loaded chunks.

use std::collections::BTreeMap;

use crate::model::item::ItemStack;
use crate::model::{EntityLook, Metadata, MetadataValue};
use orewyn_shared::world::{ChunkPos, Frame, PlacedBody, SavedPlaced, Stand};
use uuid::Uuid;

use super::body::{Bodies, Worn};
use super::scene::{Scene, input, turned};
use super::source::Source;
use crate::kernel::entity_tracking::EntityKind;
use crate::kernel::events::wire::TargetEntity;
use crate::kernel::store::EntityId;
use crate::kernel::structure_blocks::placed_size;
use crate::kernel::targets::vanilla;
use crate::kernel::tick::State;

/// The entity flag of an invisible entity, at index 0.
const INVISIBLE: i8 = 0x20;

/// The entity data indices of an armour stand, a hanging entity, a frame and a painting.
const STAND_FLAGS: u8 = 15;
const POSE: u8 = 16;
const DIRECTION: u8 = 8;
const FRAME_ITEM: u8 = 9;
const FRAME_TURN: u8 = 10;
const VARIANT: u8 = 9;
const CUSTOM_NAME: u8 = 2;
const NAME_VISIBLE: u8 = 3;
/// The entity data index of the colour of a cushion.
const COLOR: u8 = 8;
/// The entity data indices of an end crystal.
const BEAM: u8 = 8;
const SHOW_BOTTOM: u8 = 9;

impl State {
    pub(super) fn add_placed(&mut self, scenes: &mut BTreeMap<String, Scene>) {
        let mut kept = BTreeMap::new();
        let mut stands = BTreeMap::new();
        let items = &self.player_settings.items;
        for (world, chunks) in &self.chunks {
            for chunk in chunks.placed_chunks() {
                for placed in chunk.placed.iter().flatten() {
                    let key = (world.clone(), placed.uuid);
                    let id = self.tracking.placed.get(&key).copied();
                    let id: EntityId = id.unwrap_or_else(|| self.store.reserve());
                    if let PlacedBody::Stand(stand) = &placed.body {
                        let worn = self.tracking.bodies.stands.remove(&id);
                        stands.insert(id, worn.unwrap_or_else(|| equipment(items, stand)));
                    }
                    kept.insert(key, id);
                    // A hanging entity is tracked and sent at the block that it occupies.
                    let at: [f64; 3] = match placed.hangs() {
                        Some((block, _)) => <[i32; 3]>::from(block).map(f64::from),
                        None => placed.position.into(),
                    };
                    let [yaw, pitch] = <[f32; 2]>::from(placed.rotation);
                    let tracked = turned(
                        input(id, crate::kernel::placed::kind(&placed.body), at),
                        yaw,
                        pitch,
                    );
                    let source = Source::Placed(world.clone(), chunk.pos, placed.uuid);
                    scenes
                        .entry(world.clone())
                        .or_default()
                        .add(tracked, source);
                }
            }
        }
        self.tracking.placed = kept;
        self.tracking.bodies.stands = stands;
    }

    /// Shows that the armour stand `uuid` of `world` got `stack` into the slot of `index`
    /// of its equipment.
    pub(crate) fn stand_dressed(&mut self, world: &str, uuid: [u8; 16], index: usize, nbt: &[u8]) {
        let key = (world.to_owned(), uuid);
        let stack = stack(&self.player_settings.items, nbt);
        let bodies = &mut self.tracking.bodies;
        // A stand that nobody tracks yet is read as a whole when it is.
        let Some(&id) = self.tracking.placed.get(&key) else {
            return;
        };
        if let Some(worn) = bodies.stands.get_mut(&id).and_then(|w| w.get_mut(index)) {
            worn.clone_from(&stack);
            bodies
                .dressed
                .extend(Bodies::slot(index).map(|s| (id, (s, stack))));
        }
    }

    /// Shows the item and the turn that the frame `uuid` of `world` has now.
    pub(crate) fn frame_changed(&mut self, world: &str, uuid: [u8; 16], frame: &Frame) {
        let Some(id) = self.placed_number(world, uuid) else {
            return;
        };
        let item = stack(&self.player_settings.items, &frame.item);
        let item = item.map_or(MetadataValue::NoItem, MetadataValue::Item);
        let data = vec![
            (FRAME_ITEM, item),
            (FRAME_TURN, MetadataValue::Int(frame.turn.into())),
        ];
        self.tracking.bodies.redescribed.push(id, data);
    }

    /// The placed entity of `world` that clients know as `id`, for plugins.
    pub(crate) fn placed_target(&self, world: &str, id: EntityId) -> Option<TargetEntity> {
        let uuid = self.placed_uuid(world, id)?;
        let chunks = self.chunks.get(world)?.placed_chunks();
        chunks
            .flat_map(|c| c.placed.clone().into_iter().flatten())
            .find(|p| p.uuid == uuid)
            .map(|p| TargetEntity {
                uuid: u128::from_be_bytes(p.uuid),
                size: placed_size(&p, self.hanging_size(&p)),
                ..vanilla(crate::kernel::placed::kind(&p.body), p.position.into())
            })
    }

    /// The UUID and look of a placed entity, for its spawn.
    pub(super) fn placed_look(
        &self,
        world: &str,
        chunk: ChunkPos,
        uuid: [u8; 16],
    ) -> Option<(Uuid, EntityLook)> {
        let chunk = self.chunks.get(world)?.full(chunk)?;
        let placed = chunk.placed.iter().flatten().find(|p| p.uuid == uuid)?;
        let look = EntityLook::Object {
            kind: EntityKind::by_name(crate::kernel::placed::kind(&placed.body))?.0,
            data: placed.hangs().map_or(0, |(_, facing)| facing.into()),
            metadata: self.placed_data(placed),
        };
        Some((Uuid::from_bytes(uuid), look))
    }

    fn placed_data(&self, placed: &SavedPlaced) -> Vec<Metadata> {
        match &placed.body {
            PlacedBody::Stand(stand) => {
                let mut data = stand_data(stand);
                data.extend(self.stand_name(&placed.nbt));
                data
            }
            PlacedBody::Frame(frame) => self.frame_data(frame),
            PlacedBody::Painting {
                facing, variant, ..
            } => vec![
                (DIRECTION, MetadataValue::Direction(*facing)),
                (VARIANT, MetadataValue::Painting(variant.as_str().into())),
            ],
            PlacedBody::Crystal { show_bottom, beam } => {
                crystal_data(*show_bottom, beam.map(<[i32; 3]>::from))
            }
            PlacedBody::Cushion { color } => vec![(COLOR, MetadataValue::Dye(*color))],
        }
    }

    /// The UUID of the placed entity of `world` that clients know as `id`.
    pub(crate) fn placed_uuid(&self, world: &str, id: EntityId) -> Option<[u8; 16]> {
        let mut placed = self.tracking.placed.iter();
        let (&(_, uuid), _) = placed.find(|((w, _), known)| w == world && **known == id)?;
        Some(uuid)
    }

    /// The world and UUID of the placed entity that clients know as `id`.
    pub(crate) fn placed_world(&self, id: EntityId) -> Option<(String, [u8; 16])> {
        let found = self.tracking.placed.iter().find(|(_, known)| **known == id);
        found.map(|(key, _)| key.clone())
    }

    /// The number that clients know the placed entity `uuid` of `world` by.
    pub(crate) fn placed_number(&self, world: &str, uuid: [u8; 16]) -> Option<EntityId> {
        self.tracking.placed.get(&(world.to_owned(), uuid)).copied()
    }

    /// The custom name in the entity NBT of a stand, and whether it always shows.
    pub(crate) fn stand_name(&self, nbt: &[u8]) -> Vec<Metadata> {
        let format = self.player_settings.items.format.as_ref();
        let format = format.filter(|_| !nbt.is_empty());
        let mut named = format
            .map(|f| f.appearance("armor_stand", nbt))
            .unwrap_or_default();
        named.retain(|(index, _)| matches!(*index, CUSTOM_NAME | NAME_VISIBLE));
        named
    }

    fn frame_data(&self, frame: &Frame) -> Vec<Metadata> {
        let mut data = vec![(DIRECTION, MetadataValue::Direction(frame.facing))];
        if frame.invisible {
            data.push((0, MetadataValue::Byte(INVISIBLE)));
        }
        if let Some(item) = stack(&self.player_settings.items, &frame.item) {
            data.push((FRAME_ITEM, MetadataValue::Item(item)));
        }
        if frame.turn != 0 {
            data.push((FRAME_TURN, MetadataValue::Int(frame.turn.into())));
        }
        data
    }
}

fn stack(items: &crate::model::item::ItemData, nbt: &[u8]) -> Option<ItemStack> {
    if nbt.is_empty() {
        return None;
    }
    items.format.as_ref()?.read_stack(&items.table, nbt)
}

fn equipment(items: &crate::model::item::ItemData, stand: &Stand) -> Worn {
    // A stand has no body or saddle slot.
    std::array::from_fn(|i| stand.equipment.get(i).and_then(|nbt| stack(items, nbt)))
}

fn crystal_data(show_bottom: bool, beam: Option<[i32; 3]>) -> Vec<Metadata> {
    let mut data = Vec::new();
    if beam.is_some() {
        data.push((BEAM, MetadataValue::OptionalPos(beam)));
    }
    if !show_bottom {
        data.push((SHOW_BOTTOM, MetadataValue::Bool(false)));
    }
    data
}

fn stand_data(stand: &Stand) -> Vec<Metadata> {
    let mut data = Vec::new();
    if stand.invisible {
        data.push((0, MetadataValue::Byte(INVISIBLE)));
    }
    if stand.flags != 0 {
        let flags = stand.flags.cast_signed();
        data.push((STAND_FLAGS, MetadataValue::Byte(flags)));
    }
    for (index, angles) in (POSE..).zip(stand.pose) {
        data.extend(angles.map(|a| (index, MetadataValue::Rotations(a))));
    }
    data
}
