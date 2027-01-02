//! Who is in a block: keeps a full block from being put there, as vanilla does, or takes what a
//! dispenser puts on.

use orewyn_shared::world::PlacedBody;
use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::physics::Aabb;

use crate::kernel::tick::State;
use crate::model::item::ItemStack;
use crate::model::{EquipmentSlot, GameMode, SoundCategory};

/// The width and height of a player, and of an armour stand.
const PLAYER: (f64, f64) = (0.6, 1.8);
pub(super) const STAND: (f64, f64) = (0.5, 1.975);

impl State {
    /// Whether a player who is no spectator, a mob or an armour stand is in the block at `pos`.
    pub(super) fn body_in(&mut self, world: &str, pos: Pos) -> bool {
        let block = Aabb::of_block(pos.into());
        let hits = |at: [f64; 3], (width, height): (f64, f64)| {
            Aabb::of_entity(at.into(), width, height).intersects(&block)
        };
        let players = self.players.values().any(|p| {
            let there = self.members.get(p).is_some_and(|w| w == world);
            let at = self.activity.positions.get(p).map(|at| [at.x, at.y, at.z]);
            there
                && self.mode_of(*p) != GameMode::Spectator
                && at.is_some_and(|at| hits(at, PLAYER))
        });
        let near = self.entities.all.close(world, &block);
        let mob = near.iter().any(|id| {
            self.entities.all.get(id).is_some_and(|e| {
                let size = e.natural.map(|n| (n.width, n.height));
                size.is_some_and(|size| hits(e.position, size))
            })
        });
        let stand = self.chunks.get(world).is_some_and(|c| {
            let mut near = c.placed_near(pos).into_iter();
            near.any(|p| {
                // As vanilla, a cushion keeps no block out.
                let low = matches!(p.body, PlacedBody::Cushion { .. });
                !low && p.hangs().is_none() && hits(p.position.into(), STAND)
            })
        });
        players || mob || stand
    }

    /// Puts one of `stack` on a player in the block at `pos` whose slot for it is free.
    pub(super) fn dress_player(&mut self, world: &str, pos: Pos, stack: &ItemStack) -> bool {
        let Some(slot) = stack.kind.equip.map(EquipmentSlot::from) else {
            return false;
        };
        let block = Aabb::of_block(pos.into());
        let mut players: Vec<_> = self.players.values().copied().collect();
        players.sort_unstable();
        let found = players.into_iter().find_map(|p| {
            let here = self.members.get(&p).is_some_and(|w| w == world);
            let at = self
                .activity
                .positions
                .get(&p)
                .map(|at| [at.x, at.y, at.z])?;
            let (width, height) = PLAYER;
            let free = |i: &crate::kernel::inventory::Inventory| i.shown(slot).is_none();
            (here
                && self.mode_of(p) != GameMode::Spectator
                && !self.deaths.is_dead(p)
                && Aabb::of_entity(at.into(), width, height).intersects(&block)
                && self.inventories.players.get(&p).is_none_or(free))
            .then_some((p, at))
        });
        let Some((player, at)) = found else {
            return false;
        };
        let inventory = self.inventory(player);
        let index = inventory.index_of(slot);
        inventory.own[index] = Some(ItemStack {
            count: 1,
            ..stack.clone()
        });
        self.show_window(player);
        if let Some(sound) = &stack.kind.equip_sound {
            self.equip_sound(world, at, sound, true);
        }
        true
    }

    /// Lets those near `at` hear an item being put on a player, or else on a stand.
    pub(super) fn equip_sound(&mut self, world: &str, at: [f64; 3], name: &str, player: bool) {
        let category = if player {
            SoundCategory::Player
        } else {
            SoundCategory::Neutral
        };
        self.sound_near(world, at, name, category, (1.0, 1.0));
    }
}
