//! Placing an armour stand, an item frame or a painting from its item
//! ([ADR i0190](../../../../../docs/adr/i0190-placed-entities-live-in-their-chunk.md)).
//!
//! `ponytail:` the `entity_data` and `custom_name` of the item are not applied. Upgrade path:
//! with the components of spawn eggs (milestone 0.3.3).

mod geometry;
mod id;
mod stand;

use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::ticks::TickRandom;
use orewyn_shared::world::{Frame, PlacedBody, SavedPlaced};

use crate::model::item::PaintingKind;
use crate::model::statistics::StatType;
use id::uuid;

use crate::model::{NamedSound, PlayerCommand, SoundCategory, SoundFrom, UseOnBlock};

use crate::kernel::chunks::WorldChunks;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// Keeps the random source of a placement apart from the others.
const HANG: u64 = 0x4A26;

/// How far a sound of volume 1 is heard.
const HEARD: f64 = 16.0;

/// What a use of the item on a block would put into the world.
struct Planned {
    entity: SavedPlaced,
    sound: NamedSound,
    from: [f64; 3],
}

impl State {
    /// Places the entity that the held item stands for. Returns `false` for an item that
    /// stands for none.
    pub(super) fn place_entity(
        &mut self,
        player: EntityId,
        used: &UseOnBlock,
        hotbar: u8,
        item: &str,
        creative: bool,
    ) -> Result<bool, String> {
        let short = item.strip_prefix("minecraft:").unwrap_or(item);
        let glowing = short == "glow_item_frame";
        if !matches!(short, "armor_stand" | "item_frame" | "painting") && !glowing {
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
        ]);
        let face = used.face as u8;
        let planned = match short {
            "armor_stand" => self.plan_stand(player, used, &mut random)?,
            "painting" => self.plan_painting(chunks, used.block, face, &mut random)?,
            _ => plan_frame(chunks, used.block, face, glowing, &mut random),
        };
        // As in vanilla, a place that cannot take it keeps the item.
        let Some(planned) = planned else {
            return Ok(true);
        };
        self.add_entity(player, planned)?;
        self.count(player, StatType::Used, item, 1);
        self.swing(player, used.hand);
        if !creative {
            self.inventory(player).use_one(hotbar);
            self.show_window(player);
        }
        Ok(true)
    }

    fn add_entity(&mut self, player: EntityId, planned: Planned) -> Result<(), String> {
        let world = self.members.get(&player).ok_or("the player is nowhere")?;
        let world = world.clone();
        let chunks = self
            .chunks
            .get_mut(&world)
            .ok_or("this world has no blocks")?;
        if !chunks.add_placed(planned.entity) {
            return Err("outside the loaded world".to_owned());
        }
        let [x, y, z] = planned.from;
        let near: Vec<EntityId> = self
            .parts
            .positions
            .iter()
            .filter(|(e, p)| {
                let (dx, dy, dz) = (p.x - x, p.y - y, p.z - z);
                self.members.get(e) == Some(&world) && dx * dx + dy * dy + dz * dz < HEARD * HEARD
            })
            .map(|(&e, _)| e)
            .collect();
        for listener in near {
            let sound = planned.sound.clone();
            let at = SoundFrom::Place(planned.from);
            self.send_command(listener, PlayerCommand::Sound(at, sound));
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
                block,
                facing: face,
                variant: kind.name.to_string(),
            };
            let size = [kind.width, kind.height];
            hanging(
                body,
                geometry::middle(block, face, size),
                face,
                "painting",
                random,
            )
        }))
    }
}

fn plan_frame(
    chunks: &WorldChunks,
    clicked: Pos,
    face: u8,
    glowing: bool,
    random: &mut TickRandom,
) -> Option<Planned> {
    let block = geometry::step(clicked, face, 1);
    let taken = taken(chunks, &[], block, face, false);
    if !geometry::holds(chunks, &[block], face) || taken.contains(&block) {
        return None;
    }
    let body = PlacedBody::Frame(Frame {
        glowing,
        block,
        facing: face,
        ..Frame::default()
    });
    let name = if glowing {
        "glow_item_frame"
    } else {
        "item_frame"
    };
    let at = geometry::middle(block, face, [1, 1]);
    Some(hanging(body, at, face, name, random))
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
            (facing == face || painting && is_painting).then(|| geometry::cells(at, facing, size))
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
    position: [f64; 3],
    face: u8,
    name: &str,
    random: &mut TickRandom,
) -> Planned {
    let entity = SavedPlaced {
        uuid: uuid(random),
        position,
        rotation: geometry::facing(face),
        body,
        nbt: Vec::new(),
    };
    Planned {
        sound: sound(name, SoundCategory::Neutral, random),
        from: position,
        entity,
    }
}
