//! The change of a stand or of what hangs, once no plugin stands in its way.

use orewyn_shared::world::game_rules::ENTITY_DROPS;
use orewyn_shared::world::{Frame, PlacedBody, SavedPlaced, Stand};

use super::{Change, PlacedChange};
use crate::kernel::entity_acts::Held;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::item::ItemStack;
use crate::model::{GameMode, SoundCategory};

impl State {
    /// Changes the placed entity, if it is still there as the change expects it.
    pub(crate) fn apply_placed(
        &mut self,
        player: EntityId,
        change: &PlacedChange,
    ) -> Result<(), &'static str> {
        let world = change.world.clone();
        // A hand does not reach into another world, as a shot or a blast does.
        let afar = matches!(change.change, Change::Knock | Change::Destroy);
        if !afar && self.members.get(&player) != Some(&world) {
            return Err("the player is elsewhere");
        }
        let creative = self.mode_of(player) == GameMode::Creative;
        let placed = self.placed_by_uuid(&world, change.uuid);
        let mut placed = placed.ok_or("it is gone")?;
        match (change.change, &mut placed.body) {
            (Change::Break, PlacedBody::Frame(f)) if f.item.is_empty() => {
                self.break_hanging(&world, &placed, creative);
                Ok(())
            }
            (Change::Break, PlacedBody::Painting { .. }) | (Change::Destroy, _) => {
                self.break_hanging(&world, &placed, creative);
                Ok(())
            }
            (Change::Fill | Change::Turn, PlacedBody::Frame(frame)) => {
                let frame = self.change_frame(player, frame, change)?;
                self.keep_frame(&world, placed, frame)
            }
            (Change::Empty | Change::Knock, PlacedBody::Frame(frame)) => {
                let frame = frame.clone();
                self.knock_out(&world, placed, frame, creative)
            }
            (Change::Dress(at) | Change::Undress(at), PlacedBody::Stand(stand)) => {
                let stand = (**stand).clone();
                self.change_stand(player, &world, (placed, stand), (at, change))
            }
            _ => Err("it changed"),
        }
    }

    /// Takes the item out of a frame and drops it, unless its taker is creative.
    pub(super) fn knock_out(
        &mut self,
        world: &str,
        placed: SavedPlaced,
        mut frame: Frame,
        creative: bool,
    ) -> Result<(), &'static str> {
        if frame.item.is_empty() {
            return Err("it changed");
        }
        let stack = self.read_item(&frame.item).ok_or("the item is unknown")?;
        if !creative && self.rules_of(world).bool(ENTITY_DROPS) {
            self.drop_from_entity(world, placed.position, stack);
        }
        frame.item = Vec::new();
        frame.turn = 0;
        self.hanging_sound(world, placed.position, "item_frame.remove_item");
        self.keep_frame(world, placed, frame)
    }

    fn keep_frame(
        &mut self,
        world: &str,
        mut placed: SavedPlaced,
        frame: Frame,
    ) -> Result<(), &'static str> {
        placed.nbt = self.frame_nbt(&placed.nbt, &frame)?;
        self.frame_changed(world, placed.uuid, &frame);
        placed.body = PlacedBody::Frame(frame);
        self.keep_placed(world, placed);
        Ok(())
    }

    pub(super) fn keep_placed(&mut self, world: &str, placed: SavedPlaced) {
        if let Some(chunks) = self.chunks.get_mut(world) {
            chunks.update_placed(placed);
        }
    }

    /// Takes the item of the hand, which must be the one that was asked about.
    fn hand_item(&mut self, player: EntityId, held: &Held) -> Result<ItemStack, &'static str> {
        let stack = self.held_in(player, held.hand, held.hotbar);
        let stack = stack.filter(|s| s.kind.name == held.item);
        let one = ItemStack {
            count: 1,
            ..stack.ok_or("the item is gone")?
        };
        if self.mode_of(player) != GameMode::Creative {
            self.inventory(player).use_one_of(held.hand, held.hotbar);
            self.show_window(player);
        }
        Ok(one)
    }

    fn change_frame(
        &mut self,
        player: EntityId,
        frame: &Frame,
        change: &PlacedChange,
    ) -> Result<Frame, &'static str> {
        let mut frame = frame.clone();
        let empty = frame.item.is_empty();
        let sound = match change.change {
            Change::Fill if empty => {
                let stack = self.hand_item(player, &change.held)?;
                frame.item = self.frame_item(&stack)?;
                "add_item"
            }
            Change::Turn if !empty => {
                frame.turn = (frame.turn + 1) % 8;
                "rotate_item"
            }
            _ => return Err("it changed"),
        };
        let at = orewyn_shared::world::hanging_middle(frame.block, frame.facing, [1, 1]);
        if let Some(world) = self.members.get(&player).cloned() {
            self.hanging_sound(&world, at, &format!("item_frame.{sound}"));
        }
        Ok(frame)
    }

    /// A stack as a frame keeps it.
    fn frame_item(&self, stack: &ItemStack) -> Result<Vec<u8>, &'static str> {
        let format = self.inventories.data.format.as_ref().ok_or("no format")?;
        let filled = format.fill_frame(&[], Some(stack), 0);
        Ok(filled.ok_or("the item cannot be written")?.0)
    }

    fn frame_nbt(&self, nbt: &[u8], frame: &Frame) -> Result<Vec<u8>, &'static str> {
        let format = self.inventories.data.format.as_ref().ok_or("no format")?;
        let item = self.read_item(&frame.item);
        let filled = format.fill_frame(nbt, item.as_ref(), frame.turn);
        Ok(filled.ok_or("the frame cannot be read")?.1)
    }

    fn change_stand(
        &mut self,
        player: EntityId,
        world: &str,
        (mut placed, mut stand): (SavedPlaced, Stand),
        (at, change): (usize, &PlacedChange),
    ) -> Result<(), &'static str> {
        let held = &change.held;
        let worn = stand.equipment.get(at).ok_or("no such slot")?.clone();
        // Before the hand is touched: a shut slot neither takes an item nor gives one.
        let format = self.inventories.data.format.as_ref();
        let open = format.and_then(|f| f.dress_stand(&placed.nbt, at, None, true));
        open.ok_or("the slot is shut")?;
        let stack = if matches!(change.change, Change::Dress(_)) {
            if !worn.is_empty() {
                return Err("the slot is taken");
            }
            Some(self.hand_item(player, held)?)
        } else {
            if self.held_in(player, held.hand, held.hotbar).is_some() {
                return Err("the hand is full");
            }
            let stack = self.read_item(&worn).ok_or("the slot is empty")?;
            let inventory = self.inventory(player);
            inventory.set_held(held.hand, held.hotbar, Some(stack));
            self.show_window(player);
            None
        };
        let format = self.inventories.data.format.as_ref().ok_or("no format")?;
        let dressed = format.dress_stand(&placed.nbt, at, stack.as_ref(), true);
        let (item, nbt) = dressed.ok_or("the slot is shut")?;
        if let Some(place) = stand.equipment.get_mut(at) {
            place.clone_from(&item);
        }
        let uuid = placed.uuid;
        let position = placed.position;
        placed.nbt = nbt;
        placed.body = PlacedBody::Stand(Box::new(stand));
        self.keep_placed(world, placed);
        self.stand_dressed(world, uuid, at, &item);
        let sound = stack.as_ref().and_then(|s| s.kind.equip_sound.clone());
        let sound = sound.unwrap_or_else(|| "minecraft:item.armor.equip_generic".into());
        let sound = sound.strip_prefix("minecraft:").unwrap_or(&sound);
        let by = SoundCategory::Player;
        self.sound_near(world, position, sound, by, (1.0, 1.0));
        Ok(())
    }
}
