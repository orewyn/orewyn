//! What a player does to a cart: putting one on a rail with the item, and hitting it until it
//! breaks (`MinecartItem.useOn`, `VehicleEntity.hurtServer`).

use orewyn_shared::world::behaviour::{BlockView, Pos};
use orewyn_shared::world::game_rules::ENTITY_DROPS;
use orewyn_shared::world::physics::Aabb;

use super::{Cart, HEIGHT, WIDTH, block_of, rail};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::GameMode;
use crate::model::item::ItemStack;
use crate::model::statistics::StatType;

pub(crate) const ITEM: &str = "minecraft:minecart";
/// The damage above which a cart breaks.
const BREAKS_AT: f32 = 40.0;
/// How far from the eyes a player reaches an entity, as far as for a player.
const REACH: f64 = 3.0;
const EYES: f64 = 1.62;

impl State {
    /// The item on the block at `pos`. Returns whether a cart appeared.
    pub(crate) fn place_cart(&mut self, player: EntityId, pos: Pos) -> bool {
        let Some(world) = self.members.get(&player).cloned() else {
            return false;
        };
        let Some(chunks) = self.chunks.get_mut(&world) else {
            return false;
        };
        let Some(track) = rail::at(chunks, pos) else {
            return false;
        };
        let [x, y, z] = pos.map(f64::from);
        let lift = if track.ascending.is_some() { 0.5 } else { 0.0 };
        let position = [x + 0.5, y + 0.0625 + lift, z + 0.5];
        chunks.carts.add(Cart::at(position));
        chunks.touch(super::chunk_at(position));
        true
    }

    /// Whether `target` is a cart of the player's world.
    pub(crate) fn is_cart(&self, player: EntityId, target: u64) -> bool {
        self.cart_of(player, target).is_some()
    }

    /// The number of the cart that clients know as `target`, in the player's world.
    fn cart_of(&self, player: EntityId, target: u64) -> Option<(String, u64)> {
        let world = self.members.get(&player)?;
        let number = self.tracking.cart_number(world, target)?;
        Some((world.clone(), number))
    }

    /// Whether the eyes of the player are near enough to the box of the cart.
    fn reaches_cart(&self, player: EntityId, cart: &Cart) -> bool {
        let Some(at) = self.parts.positions.get(&player) else {
            return false;
        };
        let body = Aabb::of_entity(cart.position, WIDTH, HEIGHT);
        let eyes = [at.x, at.y + EYES, at.z];
        let away: f64 = (0..3)
            .map(|a| {
                let off = (body.min[a] - eyes[a]).max(eyes[a] - body.max[a]).max(0.0);
                off * off
            })
            .sum();
        away <= REACH * REACH
    }

    /// The attack packet on a cart, `since` ticks into the cooldown of the player.
    pub(crate) fn attack_cart(&mut self, player: EntityId, target: u64, since: Option<u64>) {
        let Some((world, number)) = self.cart_of(player, target) else {
            return;
        };
        let mode = self.mode_of(player);
        let strength = self.blow_strength(player, since);
        let Some(mut cart) = self
            .chunks
            .get_mut(&world)
            .and_then(|c| c.carts.take(number))
        else {
            return;
        };
        let mut breaks = false;
        if mode != GameMode::Spectator && self.reaches_cart(player, &cart) {
            cart.hurt_dir = -cart.hurt_dir;
            cart.hurt_time = 10;
            cart.damage += strength * 10.0;
            cart.changed = true;
            breaks = mode == GameMode::Creative || cart.damage > BREAKS_AT;
        }
        let at = block_of(cart.position);
        let Some(chunks) = self.chunks.get_mut(&world) else {
            return;
        };
        chunks.touch(super::chunk_at(cart.position));
        let drops = breaks && mode != GameMode::Creative && chunks.game_rules().bool(ENTITY_DROPS);
        if !breaks {
            chunks.carts.put(number, cart);
        }
        if drops {
            self.drop_cart(&world, at);
        }
    }

    fn drop_cart(&mut self, world: &str, at: Pos) {
        let kind = self.inventories.data.table.get(ITEM);
        if let Some(stack) = kind.and_then(|k| ItemStack::new(k, 1)) {
            self.drop_from_block(world, at, stack);
        }
    }

    /// Lets each player push the carts that they walk into.
    pub(crate) fn push_carts(&mut self) {
        let pushers: Vec<(String, [f64; 3], Aabb)> = self
            .players
            .values()
            .filter_map(|&player| {
                let world = self.members.get(&player)?;
                let p = self.parts.positions.get(&player)?;
                let at = [p.x, p.y, p.z];
                let body = Aabb::of_entity(at, 0.6, self.player_height(player));
                (self.mode_of(player) != GameMode::Spectator).then(|| (world.clone(), at, body))
            })
            .collect();
        for (world, at, body) in pushers {
            if let Some(chunks) = self.chunks.get_mut(&world) {
                chunks.carts.push_by(at, body);
            }
        }
    }

    /// Counts a placed cart as used and takes it from a player who is not in creative.
    pub(crate) fn used_cart(&mut self, player: EntityId, hotbar: u8, creative: bool) {
        self.count(player, StatType::Used, ITEM, 1);
        if !creative {
            self.inventory(player).use_one(hotbar);
            self.show_window(player);
        }
    }
}
