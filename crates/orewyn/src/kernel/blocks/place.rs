//! Placing blocks with the held item.

use crate::model::BlockDeed;
use crate::model::item::ItemStack;
use crate::model::statistics::StatType;
use crate::model::{Face, Hand, UseOnBlock};
use orewyn_shared::world::CartKind;
use orewyn_shared::world::behaviour::{BlockView, Effect, Placed, Placement, Pos, Side};

use super::asked::{PLACE_BLOCK, Placing};
use super::effects::Cue;
use super::write::Editor;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// Half the width and the height of a standing player.
const HALF_WIDTH: f64 = 0.3;
const HEIGHT: f64 = 1.8;

pub(crate) const fn side(face: Face) -> Side {
    match face {
        Face::Down => Side::Down,
        Face::Up => Side::Up,
        Face::North => Side::North,
        Face::South => Side::South,
        Face::West => Side::West,
        Face::East => Side::East,
    }
}

impl State {
    /// A use of the held item on a block: opens the block's screen, or else places.
    pub(super) fn use_on_block(
        &mut self,
        player: EntityId,
        used: &UseOnBlock,
        hotbar: u8,
    ) -> Result<(), String> {
        // ponytail: only the main hand places. Upgrade path: the off hand.
        if used.hand != Hand::Main {
            return Ok(());
        }
        let held = self
            .inventory(player)
            .own
            .get(36 + usize::from(hotbar))
            .and_then(Clone::clone);
        let sneaking = self.body(player).stance.sneaking;
        within_block(used.cursor).and_then(|()| self.may_change_all(player, [used.block]))?;
        let opens = self.game_mode(player) != crate::model::GameMode::Spectator
            && !(sneaking && held.is_some());
        if opens
            && self.reaches(player, used.block)
            && self.use_block(player, used, hotbar, held.as_ref())?
        {
            self.swing(player, used.hand);
            return Ok(());
        }
        let Some(held) = held else {
            return Ok(());
        };
        let creative = self.may_build(player, used.block)?;
        if let Some(cart) = CartKind::of(&held.kind.name) {
            if self.place_cart(player, used.block, cart) {
                self.used_cart(player, hotbar, &held.kind.name, creative);
                self.swing(player, used.hand);
            }
            return Ok(());
        }
        if self.light_on_block(player, used, hotbar, &held, creative) {
            return Ok(());
        }
        let at = self
            .parts
            .positions
            .get(&player)
            .ok_or("the player is nowhere")?;
        let (yaw, pitch) = (at.yaw, at.pitch);
        let clicked = Some((used.block, used.face, used.cursor));
        if self.use_held(player, hotbar, clicked, (yaw, pitch))? {
            self.block_deed(player, BlockDeed::ItemUsedOn, used.block, Some(&held));
            self.block_deed(player, BlockDeed::Used, used.block, Some(&held));
            self.swing(player, used.hand);
            return Ok(());
        }
        if self.place_entity(player, used, hotbar, &held.kind.name, creative)? {
            return Ok(());
        }
        let placement = Placement {
            item: &held.kind.name,
            against: used.block,
            face: side(used.face),
            cursor: used.cursor,
            yaw,
            pitch,
            sneaking,
        };
        let mut states = self.placed_states(player, &placement)?;
        if let Some((_, state)) = states.first_mut() {
            *state = self.with_kept_state(player, *state, &held);
        }
        if states.is_empty() {
            return Ok(());
        }
        let placed: Vec<u32> = states.iter().map(|(_, s)| *s).collect();
        self.may_use_game_master(player, &placed, None)?;
        self.may_change_all(player, states.iter().map(|(p, _)| *p))?;
        self.room_for(player, &states)?;
        let placing = Placing {
            hotbar,
            creative,
            held,
            states,
        };
        if self.watched(PLACE_BLOCK) {
            return self.hold_place(player, used.block, placing);
        }
        self.place(player, &placing)
    }

    /// Puts the blocks in the world and takes the item.
    pub(super) fn place(&mut self, player: EntityId, placing: &Placing) -> Result<(), String> {
        let Placing {
            hotbar,
            creative,
            held,
            states,
        } = placing;
        self.put(player, states)?;
        self.count(player, StatType::Used, &held.kind.name, 1);
        if let Some(&(pos, state)) = states.first() {
            self.fill_placed(player, pos, state, held);
            self.block_deed(player, BlockDeed::Placed, pos, Some(held));
        }
        self.swing(player, Hand::Main);
        if !creative {
            self.inventory(player).use_one(*hotbar);
            self.show_window(player);
        }
        Ok(())
    }

    /// A click that the block answers: a campfire, a screen or its own behaviour.
    fn use_block(
        &mut self,
        player: EntityId,
        used: &UseOnBlock,
        hotbar: u8,
        held: Option<&ItemStack>,
    ) -> Result<bool, String> {
        let fuels = held.is_some_and(|i| i.kind.name == "minecraft:glowstone");
        if self.use_bed(player, used.block) {
            self.block_deed(player, BlockDeed::UsedWithoutItem, used.block, held);
        } else if self.use_anchor(player, used.block, hotbar) {
            let deed = if fuels {
                BlockDeed::ItemUsedOn
            } else {
                BlockDeed::UsedWithoutItem
            };
            self.block_deed(player, deed, used.block, held);
        } else if self.use_display(player, used, side(used.face), hotbar)
            || self.use_campfire(player, used.block, hotbar)
        {
            self.block_deed(player, BlockDeed::ItemUsedOn, used.block, held);
        } else if self.open_container(player, used.block) {
            self.block_deed(player, BlockDeed::UsedWithoutItem, used.block, held);
        } else if !self.click_block(player, used, hotbar)? {
            return Ok(false);
        }
        self.block_deed(player, BlockDeed::Used, used.block, held);
        Ok(true)
    }

    /// Asks the providers in turn what the item places.
    fn placed_states(
        &self,
        player: EntityId,
        placement: &Placement<'_>,
    ) -> Result<Vec<(Pos, u32)>, String> {
        let chunks = self
            .members
            .get(&player)
            .and_then(|w| self.chunks.get(w))
            .ok_or("this world has no blocks")?;
        for provider in &chunks.providers.blocks {
            match provider.place(chunks, placement) {
                Placed::NotMine => {}
                Placed::Refused => return Err("the block cannot go there".to_owned()),
                Placed::Blocks(states) => return Ok(states),
            }
        }
        // An item that places no block does nothing here.
        Ok(Vec::new())
    }

    /// Whether the blocks are in the loaded world and no player stands where one goes.
    fn room_for(&self, player: EntityId, states: &[(Pos, u32)]) -> Result<(), String> {
        let world = self.members.get(&player).ok_or("the player is nowhere")?;
        let chunks = self.chunks.get(world).ok_or("this world has no blocks")?;
        for (pos, state) in states {
            chunks.state(*pos).ok_or("outside the loaded world")?;
            let full = chunks.traits(*state).is_some_and(|t| t.full_cube);
            if full && self.parts.inside(&self.members, world, *pos) {
                return Err("a player is in the way".to_owned());
            }
        }
        Ok(())
    }

    fn put(&mut self, player: EntityId, states: &[(Pos, u32)]) -> Result<(), String> {
        self.room_for(player, states)?;
        let world = self.members.get(&player).ok_or("the player is nowhere")?;
        let chunks = self
            .chunks
            .get_mut(world)
            .ok_or("this world has no blocks")?;
        let changed = self.blocks.changed.entry(world.clone()).or_default();
        let mut editor = Editor::new(chunks, changed);
        for &(pos, mut state) in states {
            editor.live(state, |live, level| {
                state = live.placement_state(level, pos, state);
            });
            editor.set(pos, state, true);
            editor.live(state, |live, level| live.placed_by(level, pos));
        }
        // The first block is the one that the player placed; the placer's client has played it.
        if let Some(&(pos, state)) = states.first() {
            let sound = editor.chunks.behaviour(state);
            if let Some(sound) = sound.and_then(|p| p.place_sound(state)) {
                let cue = Cue::new(pos, Effect::Sound(sound)).except(Some(player));
                editor.changed.cues.push(cue);
            }
        }
        Ok(())
    }
}

impl crate::kernel::partition::Partitions {
    /// Whether a player of the world stands in the block at `pos`.
    ///
    /// `ponytail:` the whole cube and a standing player. Upgrade path: the collision shapes of
    /// 0.2.0.
    pub(crate) fn inside(
        &self,
        members: &std::collections::BTreeMap<EntityId, String>,
        world: &str,
        [x, y, z]: Pos,
    ) -> bool {
        let overlaps = |low: f64, high: f64, block: i32| {
            let block = f64::from(block);
            low < block + 1.0 && high > block
        };
        self.positions.iter().any(|(e, p)| {
            members.get(e).is_some_and(|w| w == world)
                && overlaps(p.x - HALF_WIDTH, p.x + HALF_WIDTH, x)
                && overlaps(p.y, p.y + HEIGHT, y)
                && overlaps(p.z - HALF_WIDTH, p.z + HALF_WIDTH, z)
        })
    }
}

/// As vanilla: a client cannot point outside the block that it clicked. NaN is outside too.
fn within_block(cursor: [f32; 3]) -> Result<(), String> {
    let within = cursor.iter().all(|c| (c - 0.5).abs() < 1.000_000_1);
    within
        .then_some(())
        .ok_or_else(|| "the click is outside the block".to_owned())
}
