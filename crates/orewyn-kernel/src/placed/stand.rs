//! What becomes of an armour stand by hand, shot and blast, as vanilla's `ArmorStand`.

use orewyn_shared::world::game_rules::BLOCK_DROPS;
use orewyn_shared::world::{PlacedBody, SavedPlaced, Stand};

use super::swap::Locks;
use super::{Change, PlacedChange};
use crate::kernel::item_flow::Cause;
use crate::kernel::store::EntityId;
use crate::kernel::structure_blocks::placed_size;
use crate::kernel::tick::State;
use crate::model::item::{CustomName, ItemStack, has_flag, stored_int};
use crate::model::particles::{ParticleData, ParticleStyle};
use crate::model::{GameMode, SoundCategory};

/// The second hit within these ticks of the first breaks a stand.
const BROKEN_WITHIN: u64 = 5;
/// The entity event with which the client wobbles a stand and plays its sound.
const WOBBLE: i8 = 32;

/// What keeps a hand from the slots of this stand.
pub(super) fn locks(placed: &SavedPlaced, stand: &Stand) -> Locks {
    let disabled = stored_int(&placed.nbt, "DisabledSlots").unwrap_or_default();
    Locks {
        disabled: disabled.cast_unsigned(),
        arms: stand.flags & Stand::ARMS != 0,
    }
}

/// Whether anything can break it: a marker and an invisible stand stay, and an invulnerable
/// one gives way to a creative player only.
pub(crate) fn breakable(placed: &SavedPlaced, stand: &Stand, creative: bool) -> bool {
    stand.flags & Stand::MARKER == 0
        && !stand.invisible
        && (creative || !has_flag(&placed.nbt, "Invulnerable"))
}

impl State {
    /// A hit by hand or a shot of a player on a stand.
    pub(super) fn strike_stand(
        &mut self,
        player: EntityId,
        world: &str,
        placed: &SavedPlaced,
        change: Change,
    ) -> Result<(), &'static str> {
        let PlacedBody::Stand(stand) = &placed.body else {
            return Err("it changed");
        };
        let mode = self.mode_of(player);
        let creative = mode == GameMode::Creative;
        if mode == GameMode::Adventure || !breakable(placed, stand, creative) {
            return Ok(());
        }
        if creative {
            self.break_stand(world, placed, None);
        } else if matches!(change, Change::Hit) && !self.hit_again(world, placed.uuid) {
            if let Some(id) = self.placed_number(world, placed.uuid) {
                self.tracking.status(world.to_owned(), id, WOBBLE);
            }
        } else {
            self.break_stand(world, placed, Some(true));
        }
        Ok(())
    }

    /// Notes a hit on a stand, and says whether it is the second one in a row.
    fn hit_again(&mut self, world: &str, uuid: [u8; 16]) -> bool {
        let tick = self.tick;
        let Some(chunks) = self.chunks.get_mut(world) else {
            return false;
        };
        let last = chunks.stands.entry(uuid).or_default().hit.replace(tick);
        last.is_some_and(|at| tick.saturating_sub(at) <= BROKEN_WITHIN)
    }

    /// Takes a stand away. `drops` says whether it leaves what it wears, and if it does,
    /// whether also itself; a creative player leaves neither.
    pub(crate) fn break_stand(&mut self, world: &str, placed: &SavedPlaced, drops: Option<bool>) {
        let at = placed.position;
        if let Some(chunks) = self.chunks.get_mut(world) {
            let pos = crate::kernel::chunks::chunk_of(at.x, at.z);
            chunks.remove_placed(pos, placed.uuid);
            chunks.stands.remove(&placed.uuid);
        }
        self.hanging_sound(world, at.into(), "armor_stand.break");
        self.stand_particles(world, placed);
        let Some(itself) = drops else { return };
        let PlacedBody::Stand(stand) = &placed.body else {
            return;
        };
        if !self.rules_of(world).bool(BLOCK_DROPS) {
            return;
        }
        if itself {
            let item = self.inventories.data.table.get("minecraft:armor_stand");
            let mut own = item.and_then(|item| ItemStack::new(item, 1));
            if let Some(name) = CustomName::of_entity(&placed.nbt) {
                own = own.map(|stack| stack.with_custom_name(&name));
            }
            if let Some(own) = own {
                self.making(Cause::Loot, |st| st.drop_from_entity(world, at.into(), own));
            }
        }
        let above = [at.x, at.y + 1.0, at.z];
        for nbt in &stand.equipment {
            let worn = self.read_item(nbt).filter(|s| !self.vanishes(s));
            if let Some(worn) = worn {
                self.drop_from_entity(world, above, worn);
            }
        }
    }

    fn stand_particles(&mut self, world: &str, placed: &SavedPlaced) {
        let [width, height] = placed_size(placed, [1, 1]);
        let planks = self.chunks.get(world).and_then(|c| c.registry());
        let Some(planks) = planks.and_then(|r| r.state_id("minecraft:oak_planks", &[])) else {
            return;
        };
        #[expect(clippy::cast_possible_truncation, reason = "a spread of a few blocks")]
        let spread = [width, height, width].map(|v| (v / 4.0) as f32);
        let [x, y, z] = <[f64; 3]>::from(placed.position);
        let at = [x, y + height * 2.0 / 3.0, z];
        let style = ParticleStyle {
            name: "block".to_owned(),
            data: ParticleData::Block(planks),
            force: false,
        };
        self.styled_particles_near(world, &style, at, (spread, 0.05), 10);
    }

    /// Swaps what a hand holds with what `slot` of the stand holds.
    pub(super) fn swap_stand(
        &mut self,
        player: EntityId,
        world: &str,
        (mut placed, mut stand): (SavedPlaced, Stand),
        (slot, change): (usize, &PlacedChange),
    ) -> Result<(), &'static str> {
        let held = &change.held;
        let stack = self.held_in(player, held.hand, held.hotbar);
        let name = stack.as_ref().map_or("", |s| s.kind.name.as_str());
        if name != held.item {
            return Err("the item is gone");
        }
        let worn = stand.equipment.get(slot).ok_or("no such slot")?.clone();
        let count = stack.as_ref().map_or(0, |s| u32::from(s.count));
        if !locks(&placed, &stand).swaps(slot, !worn.is_empty(), count) {
            return Err("the slot is shut");
        }
        let creative = self.mode_of(player) == GameMode::Creative;
        // A creative player keeps what goes into an empty slot, and others one of several.
        let kept = stack.clone().and_then(|s| {
            let count = if creative { s.count } else { s.count - 1 };
            (worn.is_empty() && count > 0).then_some(ItemStack { count, ..s })
        });
        let taken = self.read_item(&worn);
        if !worn.is_empty() && taken.is_none() {
            return Err("the item is unknown");
        }
        let put = stack.map(|s| ItemStack { count: 1, ..s });
        let format = self.inventories.data.format.as_ref().ok_or("no format")?;
        let dressed = format.dress_stand(&placed.nbt, slot, put.as_ref(), false);
        let (item, nbt) = dressed.ok_or("the stand cannot be read")?;
        let inventory = self.inventory(player);
        inventory.set_held(held.hand, held.hotbar, kept.or(taken));
        self.show_window(player);
        if let Some(place) = stand.equipment.get_mut(slot) {
            place.clone_from(&item);
        }
        let (uuid, position) = (placed.uuid, placed.position);
        placed.nbt = nbt;
        placed.body = PlacedBody::Stand(Box::new(stand));
        self.keep_placed(world, placed);
        self.stand_dressed(world, uuid, slot, &item);
        let sound = put.as_ref().and_then(|s| s.kind.equip_sound.clone());
        let sound = sound.unwrap_or_else(|| "minecraft:item.armor.equip_generic".into());
        let sound = sound.strip_prefix("minecraft:").unwrap_or(&sound);
        let by = SoundCategory::Player;
        self.sound_near(world, position.into(), sound, by, (1.0, 1.0));
        Ok(())
    }

    /// Names a stand as the name tag in the hand is named.
    pub(super) fn name_stand(
        &mut self,
        player: EntityId,
        world: &str,
        placed: &SavedPlaced,
        change: &PlacedChange,
    ) -> Result<(), &'static str> {
        let held = &change.held;
        let tag = self.held_in(player, held.hand, held.hotbar);
        let tag = tag.filter(|s| s.kind.name == held.item);
        let name = tag.and_then(|s| s.custom_name()).ok_or("no name")?;
        let data = name.on_entity(&[]).ok_or("the name cannot be written")?;
        let format = self
            .player_settings
            .items
            .format
            .as_ref()
            .ok_or("no format")?;
        let named = format
            .stand_with(placed, &data)
            .ok_or("the stand cannot be read")?;
        let uuid = named.uuid;
        let shown = self.custom_name(&named.nbt);
        self.keep_placed(world, named);
        if let Some(id) = self.placed_number(world, uuid) {
            self.tracking.redescribe(id, shown);
        }
        if self.mode_of(player) != GameMode::Creative {
            self.inventory(player).use_one_of(held.hand, held.hotbar);
            self.show_window(player);
        }
        Ok(())
    }
}
