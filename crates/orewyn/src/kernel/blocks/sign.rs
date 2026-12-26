//! Signs by hand, as vanilla's `SignBlock` and `SignBlockEntity`: a placed sign opens its
//! editor, a click edits it again, dyes, ink sacs and honeycomb change it.

mod click;
mod face;

use orewyn_shared::world::behaviour::{Effect, Pos};

use self::face::{WALL_OFFSET, applies, faces_front};
use crate::kernel::blocks::effects::Cue;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::statistics::StatType;
use crate::model::{
    BlockDeed, ClientAction, Face, Hand, PlayerCommand, SignEdit, SignState, SignSubmit, UseOnBlock,
};

/// How far a player may be from a sign that it edits: its reach and vanilla's 4 more.
const EDIT_REACH: f64 = 9.0;
/// The level event of the particles of waxing.
const WAXED: i32 = 3003;

impl State {
    /// The block entity type of the sign at `pos`, `None` for any other block.
    fn sign_at(&self, world: &str, pos: Pos) -> Option<&'static str> {
        let name = self.name_of_block(world, pos)?;
        if !name.ends_with("_sign") {
            return None;
        }
        Some(if name.ends_with("_hanging_sign") {
            "minecraft:hanging_sign"
        } else {
            "minecraft:sign"
        })
    }

    pub(crate) fn sign_state(&self, world: &str, pos: Pos) -> SignState {
        let format = self.container_format(world);
        let chunks = self.chunks.get(world);
        let nbt = chunks.and_then(|c| c.block_entity(pos)).unwrap_or_default();
        format.map(|f| f.sign_state(nbt)).unwrap_or_default()
    }

    /// Changes the sign's block entity and shows it. Returns whether anything changed.
    pub(crate) fn edit_sign(&mut self, world: &str, pos: Pos, edit: &SignEdit) -> bool {
        let Some((format, entity)) = self.container_format(world).zip(self.sign_at(world, pos))
        else {
            return false;
        };
        let Some(chunks) = self.chunks.get_mut(world) else {
            return false;
        };
        let old = chunks.block_entity(pos).unwrap_or_default();
        let Some(new) = format.edit_sign(old, entity, edit) else {
            return false;
        };
        chunks.set_block_entity(pos, new);
        self.block_entity_written(world, pos);
        true
    }

    fn facing_front(&self, player: EntityId, world: &str, pos: Pos) -> bool {
        let Some(at) = self.activity.positions.get(&player) else {
            return true;
        };
        let turned = self.property(world, pos, "rotation");
        let turned = turned.and_then(|r| r.parse::<u8>().ok());
        let (yaw, wall) = if let Some(rotation) = turned {
            (f64::from(rotation) * 22.5, 0.0)
        } else {
            let yaw = match self.property(world, pos, "facing") {
                Some("west") => 90.0,
                Some("north") => 180.0,
                Some("east") => 270.0,
                _ => 0.0,
            };
            // A hanging sign hangs in the middle of its block.
            let hanging = self.sign_at(world, pos) == Some("minecraft:hanging_sign");
            (yaw, if hanging { 0.0 } else { WALL_OFFSET })
        };
        faces_front(pos, yaw, wall, (at.x, at.z))
    }

    /// Whether another player has the editor of this sign open and is still near it.
    fn edited_by_other(&self, player: EntityId, world: &str, pos: Pos) -> bool {
        let mut others = self
            .blocks
            .editing
            .iter()
            .filter(|(e, (w, p))| **e != player && w == world && *p == pos);
        others.any(|(e, _)| self.within(*e, pos, EDIT_REACH))
    }

    /// Lets the player type on a face, once the blocks of this tick are sent.
    fn open_editor(&mut self, player: EntityId, world: String, pos: Pos, front: bool) {
        self.blocks.editing.insert(player, (world, pos));
        self.blocks.editors.push((player, pos, front));
    }

    /// Sends the editors that were opened in this tick.
    pub(super) fn send_sign_editors(&mut self) {
        for (player, pos, front) in std::mem::take(&mut self.blocks.editors) {
            self.send_command(player, PlayerCommand::OpenSignEditor { pos, front });
        }
    }

    /// A sign that was just placed gets its block entity and opens on its front, unless the
    /// item brought a text of its own that the editor cannot change.
    pub(super) fn open_placed_sign(&mut self, player: EntityId, pos: Pos) {
        let Some(world) = self.members.get(&player).cloned() else {
            return;
        };
        if self.sign_at(&world, pos).is_none() {
            return;
        }
        let blank = SignEdit::Glow {
            front: true,
            on: false,
        };
        let has_entity = self
            .chunks
            .get(&world)
            .is_some_and(|c| c.block_entity(pos).is_some());
        if !has_entity {
            self.edit_sign(&world, pos, &blank);
        }
        let state = self.sign_state(&world, pos);
        if !state.waxed && state.faces[0].editable {
            self.open_editor(player, world, pos, true);
        }
    }

    /// A click on a sign. `None` when the click is left to what comes next.
    pub(super) fn use_sign(
        &mut self,
        player: EntityId,
        used: &UseOnBlock,
        hotbar: u8,
    ) -> Option<BlockDeed> {
        let (world, pos) = (self.members.get(&player)?.clone(), used.block);
        let hanging = self.sign_at(&world, pos)? == "minecraft:hanging_sign";
        let held = self.inventory(player).in_hand(Hand::Main, hotbar);
        let held = held.map(|i| i.kind.name.clone());
        // Another hanging sign goes on below this one.
        let chains = held.as_ref().is_some_and(|i| i.ends_with("_hanging_sign"));
        if hanging && chains && used.face == Face::Down {
            return None;
        }
        let front = self.facing_front(player, &world, pos);
        let state = self.sign_state(&world, pos);
        let face = state.faces[usize::from(!front)];
        let may_build = self.may_build(player, pos).is_ok();
        let free = may_build && !self.edited_by_other(player, &world, pos);
        if let Some(item) = held
            && free
            && !state.waxed
            && let Some((edit, sound)) = applies(&item, front)
            // Only honeycomb goes on a blank face.
            && (face.written || edit == SignEdit::Wax)
            && self.edit_sign(&world, pos, &edit)
        {
            self.applied(player, &world, pos, (&item, hotbar), &edit);
            self.block_sound(&world, pos, sound, 1.0);
            return Some(BlockDeed::ItemUsedOn);
        }
        let ran = self.click_sign(player, &world, pos, front);
        if state.waxed {
            let sound = if hanging {
                "block.hanging_sign.waxed_interact_fail"
            } else {
                "block.sign.waxed_interact_fail"
            };
            self.block_sound(&world, pos, sound, 1.0);
        } else if ran {
        } else if free && face.editable {
            self.open_editor(player, world, pos, front);
        } else {
            return None;
        }
        Some(BlockDeed::UsedWithoutItem)
    }

    /// What follows an item that changed a sign: it is used up, counted and, for wax, seen.
    fn applied(
        &mut self,
        player: EntityId,
        world: &str,
        pos: Pos,
        (item, hotbar): (&str, u8),
        edit: &SignEdit,
    ) {
        self.count(player, StatType::Used, item, 1);
        if self.game_mode(player) != crate::model::GameMode::Creative {
            self.inventory(player).use_one_of(Hand::Main, hotbar);
            self.show_window(player);
        }
        if *edit == SignEdit::Wax {
            let effect = Effect::Level {
                event: WAXED,
                data: 0,
            };
            let changed = self.blocks.changed.entry(world.to_owned()).or_default();
            changed.cues.push(Cue::new(pos, effect));
        }
    }

    /// Takes what the sign editor sends. Returns whether the action was that.
    pub(crate) fn sign_action(&mut self, player: EntityId, action: &ClientAction) -> bool {
        let ClientAction::SignText(sent) = action else {
            return false;
        };
        self.write_sign(player, sent);
        true
    }

    /// Writes the lines, if this player's editor is open on this sign and it is near.
    fn write_sign(&mut self, player: EntityId, sent: &SignSubmit) {
        let pos = sent.pos;
        let open = self
            .blocks
            .editing
            .get(&player)
            .is_some_and(|(w, p)| *p == pos && self.members.get(&player) == Some(w));
        if !open || !self.within(player, pos, EDIT_REACH) {
            return;
        }
        let Some((world, _)) = self.blocks.editing.remove(&player) else {
            return;
        };
        if self.sign_state(&world, pos).waxed || self.may_change_all(player, [pos]).is_err() {
            return;
        }
        if self.ask_sign(player, sent) {
            return;
        }
        let edit = SignEdit::Lines {
            front: sent.front,
            lines: sent.lines.clone(),
        };
        self.edit_sign(&world, pos, &edit);
    }
}
