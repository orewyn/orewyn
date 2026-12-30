//! Placing an armour stand, an item frame, a painting or an end crystal from its item
//! ([ADR-0262](../../../../../docs/adr/ADR-0262-placed-entities-live-in-their-chunk.md)).
//!
//! What is placed takes the custom name of its item, and gives it back when it breaks. A stand
//! also takes the `entity_data` of its item.
//!
//! `ponytail:` frames and paintings do not take the `entity_data` of their item. Upgrade path:
//! as for stands.

mod asking;
mod crystal;
mod frame;
mod geometry;
mod id;
mod stand;
mod survive;

use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::ticks::TickRandom;
use orewyn_shared::world::{PlacedBody, SavedPlaced, hanging_middle, hanging_rotation};

use crate::kernel::entity_acts::PLACE_HANGING;
use crate::model::item::PaintingKind;
use id::uuid;

use crate::model::{Hand, NamedSound, SoundCategory, UseOnBlock};

use crate::kernel::chunks::WorldChunks;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// Keeps the random source of a placement apart from the others.
const HANG: u64 = 0x4A26;

/// What a use of the item on a block would put into the world.
struct Planned {
    entity: SavedPlaced,
    /// The blocks that it takes.
    cells: Vec<Pos>,
    sound: Option<NamedSound>,
    from: [f64; 3],
}

impl State {
    /// Places the entity that the held item stands for. Returns `false` for an item that
    /// stands for none.
    pub(crate) fn place_entity(
        &mut self,
        player: EntityId,
        used: &UseOnBlock,
        hotbar: u8,
        item: &str,
        creative: bool,
    ) -> Result<bool, String> {
        let short = item.strip_prefix("minecraft:").unwrap_or(item);
        let glowing = short == "glow_item_frame";
        if !matches!(
            short,
            "armor_stand" | "item_frame" | "painting" | "end_crystal"
        ) && !glowing
        {
            return Ok(false);
        }
        let world = self.members.get(&player).ok_or("the player is nowhere")?;
        let chunks = self.chunks.get(world).ok_or("this world has no blocks")?;
        let [x, y, z] = used.block.map(i32::cast_unsigned);
        let mut random = TickRandom::new(&[
            chunks.seed().cast_unsigned(),
            HANG,
            self.tick,
            u64::from(x),
            u64::from(y),
            u64::from(z),
            used.face as u64,
            player.0,
        ]);
        let face = used.face as u8;
        let planned = match short {
            "armor_stand" => self.plan_stand(player, used, &mut random)?,
            "end_crystal" => self.plan_crystal(player, used.block, &mut random)?,
            "painting" => self.plan_painting(chunks, used.block, face, &mut random)?,
            _ => self.plan_frame(chunks, used.block, face, glowing, &mut random),
        };
        // An error resends the inventory, in which the client may have taken one.
        let mut planned = planned.ok_or("there is no room for it")?;
        if planned.entity.hangs().is_some() {
            planned.entity = self.hanging_of_item(player, (used.hand, hotbar), planned.entity);
        } else if matches!(planned.entity.body, PlacedBody::Stand(_)) {
            planned.entity = self.stand_of_item(player, (used.hand, hotbar), planned.entity);
        }
        if let Some((block, face)) = planned.entity.hangs() {
            let at = (block.into(), face);
            let asked = self.ask_plugins(PLACE_HANGING, |st| {
                st.asking_hang(player, *used, hotbar, (item, creative), at)
            });
            if asked.is_none() {
                return Ok(true);
            }
        }
        self.add_entity(player, planned)?;
        self.used(player, item);
        self.swing(player, used.hand);
        if !creative {
            self.inventory(player).use_one(hotbar);
            self.show_window(player);
        }
        Ok(true)
    }

    /// The frame or painting under the custom name of its item. A named one has its whole
    /// compound, so that its `id` and `UUID` are saved with the name.
    fn hanging_of_item(
        &mut self,
        player: EntityId,
        (hand, hotbar): (Hand, u8),
        entity: SavedPlaced,
    ) -> SavedPlaced {
        let held = self.held_in(player, hand, hotbar);
        let name = held.and_then(|s| s.custom_name());
        let data = name.and_then(|n| n.on_entity(&[]));
        let format = self.player_settings.items.format.as_ref();
        data.zip(format)
            .and_then(|(data, format)| format.stand_with(&entity, &data))
            .unwrap_or(entity)
    }

    fn add_entity(&mut self, player: EntityId, planned: Planned) -> Result<(), String> {
        self.inside_border(player, planned.cells.iter().copied())?;
        let world = self.members.get(&player).ok_or("the player is nowhere")?;
        let world = world.clone();
        let chunks = self
            .chunks
            .get_mut(&world)
            .ok_or("this world has no blocks")?;
        if !chunks.add_placed(planned.entity) {
            return Err("outside the loaded world".to_owned());
        }
        if let Some(sound) = &planned.sound {
            self.play_named(&world, planned.from, sound);
        }
        Ok(())
    }

    fn plan_painting(
        &self,
        chunks: &WorldChunks,
        clicked: Pos,
        face: u8,
        random: &mut TickRandom,
    ) -> Result<Option<Planned>, String> {
        if face < 2 {
            return Err("a painting hangs on a wall".to_owned());
        }
        let block = geometry::step(clicked, face, 1);
        let kinds = &self.player_settings.items.paintings;
        let others = taken(chunks, kinds, block, face, true);
        let fits: Vec<&PaintingKind> = kinds
            .iter()
            .filter(|k| {
                let cells = geometry::cells(block, face, [k.width, k.height]);
                geometry::holds(chunks, &cells, face) && !cells.iter().any(|c| others.contains(c))
            })
            .collect();
        let area = |k: &PaintingKind| u16::from(k.width) * u16::from(k.height);
        let Some(largest) = fits.iter().map(|k| area(k)).max() else {
            return Ok(None);
        };
        let best: Vec<_> = fits.into_iter().filter(|k| area(k) == largest).collect();
        let count = u32::try_from(best.len()).unwrap_or(u32::MAX);
        let pick = usize::try_from(random.next_below(count)).unwrap_or_default();
        Ok(best.get(pick).map(|kind| {
            let body = PlacedBody::Painting {
                block: block.into(),
                facing: face,
                variant: kind.name.to_string(),
            };
            let size = [kind.width, kind.height];
            let at = hanging_middle(block.into(), face, size);
            let cells = geometry::cells(block, face, size);
            hanging(body, cells, at.into(), face, "painting", random)
        }))
    }
}

/// The blocks near `block` that no new hanging entity of this face can take: those of the
/// ones that face the same way, and for a painting those of every painting.
///
/// `ponytail:` a painting of a variant that the data does not list takes one block. Upgrade
/// path: the sizes of every variant.
fn taken(
    chunks: &WorldChunks,
    kinds: &[PaintingKind],
    block: Pos,
    face: u8,
    painting: bool,
) -> Vec<Pos> {
    let near = chunks.placed_near(block);
    near.iter()
        .filter_map(|p| {
            let (at, facing) = p.hangs()?;
            let (size, is_painting) = match &p.body {
                PlacedBody::Painting { variant, .. } => {
                    let kind = kinds.iter().find(|k| *k.name == *variant.as_str());
                    (kind.map_or([1, 1], |k| [k.width, k.height]), true)
                }
                _ => ([1, 1], false),
            };
            (facing == face || painting && is_painting)
                .then(|| geometry::cells(at.into(), facing, size))
        })
        .flatten()
        .collect()
}

fn sound(name: &str, category: SoundCategory, random: &mut TickRandom) -> NamedSound {
    NamedSound {
        name: format!("minecraft:entity.{name}.place"),
        category,
        volume: 1.0,
        pitch: 1.0,
        seed: random.next_u64().cast_signed(),
    }
}

fn hanging(
    body: PlacedBody,
    cells: Vec<Pos>,
    position: [f64; 3],
    face: u8,
    name: &str,
    random: &mut TickRandom,
) -> Planned {
    let entity = SavedPlaced {
        uuid: uuid(random),
        position: position.into(),
        rotation: hanging_rotation(face),
        body,
        nbt: Vec::new(),
        values: Vec::new(),
    };
    Planned {
        sound: Some(sound(name, SoundCategory::Neutral, random)),
        from: position,
        entity,
        cells,
    }
}
