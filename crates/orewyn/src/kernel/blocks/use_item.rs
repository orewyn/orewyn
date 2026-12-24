//! Using the held item for what its provider knows: buckets, bone meal, flint and steel.

use crate::model::statistics::StatType;
use crate::model::{Face, GameMode, Hand, UseItem};
use orewyn_shared::world::behaviour::{Held, ItemUse, Pos, Used};
use orewyn_shared::world::ticks::{Reaction, TickRandom};

use super::react::Reactor;
use super::write::Editor;
use super::{place, reach::EYES};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// Keeps the random source of an item use apart from those of ticks.
const USE: u64 = 0x115E;

/// What a provider's answer means for the kernel.
pub(super) fn answer(used: Used) -> Result<Option<(Reaction, Held)>, String> {
    match used {
        Used::NotMine => Ok(None),
        Used::Refused => Err("the item cannot be used there".to_owned()),
        Used::Done { reaction, held } => Ok(Some((reaction, held))),
    }
}

impl State {
    /// A use of the held item in the air, at what the player looks at.
    pub(super) fn use_in_air(
        &mut self,
        player: EntityId,
        used: &UseItem,
        hotbar: u8,
    ) -> Result<(), String> {
        // ponytail: the providers see only the main hand, as for placing.
        let [yaw, pitch] = used.rotation;
        if self.throw(player, used.hand, hotbar, used.rotation) {
            return Ok(());
        }
        if used.hand == Hand::Main && self.use_held(player, hotbar, None, (yaw, pitch))? {
            return Ok(());
        }
        self.equip_held(player, used.hand, hotbar);
        self.start_eating(player, used.hand);
        Ok(())
    }

    pub(super) fn use_random(&self, seed: i64, eyes: [f64; 3]) -> TickRandom {
        let [x, y, z] = eyes.map(f64::to_bits);
        TickRandom::new(&[seed.cast_unsigned(), USE, self.tick, x, y, z])
    }

    /// Asks the providers what the held item does. Returns whether one of them answered.
    pub(super) fn use_held(
        &mut self,
        player: EntityId,
        hotbar: u8,
        clicked: Option<(Pos, Face, [f32; 3])>,
        (yaw, pitch): (f32, f32),
    ) -> Result<bool, String> {
        let Some(item) = self.hotbar_item(player, hotbar) else {
            return Ok(false);
        };
        // Vanilla's `block_interaction_range` without modifiers.
        let reach = match self.game_mode(player) {
            GameMode::Creative => 5.0,
            _ => 4.5,
        };
        let at = self
            .parts
            .positions
            .get(&player)
            .ok_or("the player is nowhere")?;
        let used = ItemUse {
            item: &item,
            reach,
            clicked: clicked.map(|(block, face, cursor)| (block, place::side(face), cursor)),
            eyes: [at.x, at.y + EYES, at.z],
            yaw,
            pitch,
        };
        let Some((reaction, held)) = self.asked(player, &used)? else {
            return Ok(false);
        };
        let creative = self.may_change(player, clicked.map(|c| c.0), &reaction)?;
        let spills = reaction.spills.clone();
        self.react_now(player, reaction)?;
        self.hand_out(player, spills, Vec::new(), None);
        self.count(player, StatType::Used, &item, 1);
        if !creative {
            self.spend(player, hotbar, held);
        }
        Ok(true)
    }

    /// The name of the item in a hotbar slot.
    pub(crate) fn hotbar_item(&mut self, player: EntityId, hotbar: u8) -> Option<String> {
        let held = self.inventory(player).hotbar(hotbar)?;
        Some(held.kind.name.clone())
    }

    /// The first provider's answer for a use.
    fn asked(
        &self,
        player: EntityId,
        used: &ItemUse<'_>,
    ) -> Result<Option<(Reaction, Held)>, String> {
        let Some(chunks) = self.members.get(&player).and_then(|w| self.chunks.get(w)) else {
            return Ok(None);
        };
        let mut random = self.use_random(chunks.seed(), used.eyes);
        for provider in &chunks.providers.blocks {
            if let Some(done) = answer(provider.use_item(chunks, used, &mut random))? {
                return Ok(Some(done));
            }
        }
        Ok(None)
    }

    /// Whether the player may change everything that a use changes. Returns whether it is in
    /// creative mode.
    fn may_change(
        &mut self,
        player: EntityId,
        clicked: Option<Pos>,
        reaction: &Reaction,
    ) -> Result<bool, String> {
        let changed = reaction.changes.iter().flat_map(|c| &c.blocks);
        let first = reaction.blocks.iter().chain(changed).map(|b| b.0);
        // A bottle changes no block: what it takes from is heard there.
        let first = first.chain(reaction.effects.iter().map(|e| e.0)).next();
        // Only the clicked or the first changed block is within reach: a tree is not.
        let Some(at) = clicked.or(first) else {
            return Err("nothing to use the item on".to_owned());
        };
        // A bucket pours beside the clicked block, which may be across the border.
        self.inside_border(player, first)?;
        self.may_build(player, at)
    }

    pub(super) fn react_now(&mut self, player: EntityId, reaction: Reaction) -> Result<(), String> {
        let watched = self.watched_changes();
        let world = self.members.get(&player).ok_or("the player is nowhere")?;
        let chunks = self
            .chunks
            .get_mut(world)
            .ok_or("this world has no blocks")?;
        let changed = self.blocks.changed.entry(world.clone()).or_default();
        Reactor {
            editor: Editor::new(chunks, changed),
            world,
            actor: Some(player),
            watched,
            deferred: &mut self.blocks.deferred,
        }
        .react(reaction);
        Ok(())
    }

    /// What the use costs in survival mode.
    pub(super) fn spend(&mut self, player: EntityId, hotbar: u8, held: Held) {
        match held {
            Held::Keep => return,
            Held::UseOne => self.inventory(player).use_one(hotbar),
            Held::Becomes(item) => {
                self.replace_one(player, hotbar, &item);
                self.bucket_deed(player, item);
            }
            Held::Edited(edit) => self.edit_one(player, hotbar, &edit),
            Held::Damage(cost) => self.wear_held(player, hotbar, cost),
        }
        self.show_window(player);
    }
}
