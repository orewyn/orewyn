//! What breaks a frame or a painting besides a swing: a shot, a blast and the loss of what
//! holds it, as vanilla's `ItemFrame` and `Painting`; and a shot or a blast on a stand.

use orewyn_shared::world::game_rules::{ENTITY_DROPS, MOB_GRIEFING};
use orewyn_shared::world::physics::Aabb;
use orewyn_shared::world::{PlacedBody, SavedPlaced, Stand};

use super::{Change, PlacedChange, breakable};
use crate::kernel::item_flow::Cause;
use crate::kernel::store::EntityId;
use crate::kernel::structure_blocks::placed_box;
use crate::kernel::tick::State;
use crate::model::item::{CustomName, ItemStack, has_flag};
use crate::model::{GameMode, Hand, SoundCategory};

impl State {
    /// The stands, frames and paintings of `world` in `space` that a shot can meet, with their
    /// boxes.
    pub(crate) fn hanging_boxes(&self, world: &str, space: Aabb) -> Vec<(EntityId, Aabb)> {
        let chunks = self.chunks.get(world).into_iter();
        let chunks = chunks.flat_map(crate::kernel::chunks::WorldChunks::placed_chunks);
        let mut found = Vec::new();
        for chunk in chunks {
            for placed in chunk.placed.iter().flatten() {
                let stands =
                    matches!(&placed.body, PlacedBody::Stand(s) if s.flags & Stand::MARKER == 0);
                if placed.hangs().is_none() && !stands {
                    continue;
                }
                let body = placed_box(placed, self.hanging_size(placed));
                if space.intersects(&body)
                    && let Some(id) = self.placed_number(world, placed.uuid)
                {
                    found.push((id, body));
                }
            }
        }
        found
    }

    /// A shot of `owner` met what clients know as `target`: a frame with an item loses it, and
    /// an empty one and a painting break. A stand breaks if the shot is `deadly` to one, as
    /// arrows and fireballs are. `false` if nothing is there that it can harm.
    pub(crate) fn hit_hanging(
        &mut self,
        world: &str,
        target: EntityId,
        owner: Option<EntityId>,
        deadly: bool,
    ) -> bool {
        let uuid = self.placed_uuid(world, target);
        let placed = uuid.and_then(|uuid| self.placed_by_uuid(world, uuid));
        let Some(placed) = placed else {
            return false;
        };
        let stand = match &placed.body {
            PlacedBody::Stand(stand) if deadly => Some(stand),
            _ if placed.hangs().is_some() => None,
            _ => return false,
        };
        let mob = owner.is_some_and(|o| self.entities.all.get(&o).is_some());
        if !self.may_harm_hanging(world, &placed, owner, mob) {
            return false;
        }
        let filled = matches!(&placed.body, PlacedBody::Frame(f) if !f.item.is_empty());
        let player = owner.filter(|o| self.members.contains_key(o));
        let mode = player.map(|p| self.mode_of(p));
        let creative = mode == Some(GameMode::Creative);
        if stand.is_some_and(|s| !breakable(&placed, s, creative))
            || stand.is_some() && mode == Some(GameMode::Adventure)
        {
            return false;
        }
        let change = if stand.is_some() {
            Change::Shot
        } else if filled {
            Change::Knock
        } else {
            Change::Destroy
        };
        self.harm_hanging(world, &placed, owner, change);
        true
    }

    /// Whether vanilla lets this harm it: what is fixed or invulnerable only gives way to a
    /// creative player, and nothing to a mob while `mob_griefing` is off.
    pub(crate) fn may_harm_hanging(
        &mut self,
        world: &str,
        placed: &SavedPlaced,
        by: Option<EntityId>,
        mob: bool,
    ) -> bool {
        let player = by.filter(|o| self.members.contains_key(o));
        let creative = player.is_some_and(|p| self.mode_of(p) == GameMode::Creative);
        let shielded = ["Fixed", "Invulnerable"]
            .iter()
            .any(|key| has_flag(&placed.nbt, key));
        (!shielded || creative) && (!mob || self.rules_of(world).bool(MOB_GRIEFING))
    }

    /// Does `change`, which is a [`Change::Knock`] or a [`Change::Destroy`]. Plugins decide
    /// about what a player caused, as about their hand.
    pub(crate) fn harm_hanging(
        &mut self,
        world: &str,
        placed: &SavedPlaced,
        by: Option<EntityId>,
        change: Change,
    ) {
        if let Some(player) = by.filter(|o| self.members.contains_key(o)) {
            let change = PlacedChange {
                world: world.to_owned(),
                uuid: placed.uuid,
                change,
                held: self.held_as(player, Hand::Main, 0),
            };
            self.change_placed(player, &change);
        } else if let (Change::Knock, PlacedBody::Frame(frame)) = (change, &placed.body) {
            // A frame whose item cannot be read keeps it.
            let _ = self.knock_out(world, placed.clone(), frame.clone(), false);
        } else if matches!(placed.body, PlacedBody::Stand(_)) {
            let itself = matches!(change, Change::Shot);
            self.break_stand(world, placed, Some(itself));
        } else {
            self.break_hanging(world, placed, false);
        }
    }

    /// Takes away a frame or a painting. Unless a creative player broke it or `entity_drops`
    /// is off, it drops itself under its name, and a frame its item too.
    pub(crate) fn break_hanging(&mut self, world: &str, placed: &SavedPlaced, creative: bool) {
        let at = placed.position;
        if let Some(chunks) = self.chunks.get_mut(world) {
            let pos = crate::kernel::chunks::chunk_of(at[0], at[2]);
            chunks.remove_placed(pos, placed.uuid);
        }
        let drops = self.rules_of(world).bool(ENTITY_DROPS);
        let kind = super::kind(&placed.body);
        // As in vanilla, a painting that leaves nothing also breaks without a sound.
        if drops || kind != "painting" {
            self.hanging_sound(world, at, &format!("{kind}.break"));
        }
        if !drops || creative {
            return;
        }
        let item = self
            .inventories
            .data
            .table
            .get(&format!("minecraft:{kind}"));
        let mut own = item.and_then(|item| ItemStack::new(item, 1));
        if let Some(name) = CustomName::of_entity(&placed.nbt) {
            own = own.map(|stack| stack.with_custom_name(&name));
        }
        let held = match &placed.body {
            PlacedBody::Frame(frame) => self.read_item(&frame.item),
            _ => None,
        };
        if let Some(own) = own {
            self.making(Cause::Loot, |st| st.drop_from_entity(world, at, own));
        }
        if let Some(held) = held {
            self.drop_from_entity(world, at, held);
        }
    }

    pub(super) fn hanging_sound(&mut self, world: &str, at: [f64; 3], name: &str) {
        let name = format!("entity.{name}");
        let by = SoundCategory::Neutral;
        self.sound_near(world, at, &name, by, (1.0, 1.0));
    }
}
