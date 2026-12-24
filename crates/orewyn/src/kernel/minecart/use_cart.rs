//! What a player does to a cart: putting one on a rail with the item, and hitting it until it
//! breaks (`MinecartItem.useOn`, `VehicleEntity.hurtServer`).

use orewyn_shared::world::CartKind;
use orewyn_shared::world::behaviour::{BlockView, Pos};
use orewyn_shared::world::game_rules::ENTITY_DROPS;
use orewyn_shared::world::physics::Aabb;

use super::{Cart, HEIGHT, WIDTH, block_of, rail};
use crate::kernel::blocks::write::Editor;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::item::ItemStack;
use crate::model::statistics::StatType;
use crate::model::{GameMode, Hand};

/// The damage above which a cart breaks.
const BREAKS_AT: f32 = 40.0;
/// How far from the eyes a player reaches an entity, as far as for a player.
const REACH: f64 = 3.0;
const EYES: f64 = 1.62;

impl State {
    /// The item of a cart of `kind` on the block at `pos`. Returns whether it appeared.
    pub(crate) fn place_cart(&mut self, player: EntityId, pos: Pos, kind: CartKind) -> bool {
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
        let mut cart = Cart::at(position);
        cart.kind = kind;
        chunks.carts.add(cart);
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

    /// A player uses a cart with `hand`: its screen opens, or a furnace cart takes fuel
    /// (`Entity.interact`).
    pub(crate) fn use_cart(&mut self, player: EntityId, target: u64, hand: Hand) {
        let Some((world, number)) = self.cart_of(player, target) else {
            return;
        };
        if self.mode_of(player) == GameMode::Spectator
            || !self.cart_in_reach(player, &world, number)
        {
            return;
        }
        let held = self.chunks.get(&world).and_then(|c| c.carts.get(number));
        let Some(kind) = held.map(|c| c.kind) else {
            return;
        };
        match kind {
            CartKind::Chest | CartKind::Hopper { .. } => self.open_cart(player, number),
            CartKind::Furnace { .. } => self.stoke_cart(player, &world, number, hand),
            CartKind::Plain | CartKind::Tnt { .. } => {}
        }
    }

    fn stoke_cart(&mut self, player: EntityId, world: &str, number: u64, hand: Hand) {
        self.sync_held(player);
        let slot = match hand {
            Hand::Main => Some(36 + usize::from(self.inventory(player).selected)),
            Hand::Off => Some(45),
        };
        let item = slot
            .and_then(|s| self.inventory(player).own.get(s)?.as_ref())
            .map(|s| s.kind.name.clone());
        let Some(p) = self.parts.positions.get(&player).copied() else {
            return;
        };
        let Some(chunks) = self.chunks.get_mut(world) else {
            return;
        };
        let Some(cart) = chunks.carts.get_mut(number) else {
            return;
        };
        let takes = cart.stoke(item.as_deref(), [p.x, p.y, p.z]);
        let chunk = super::chunk_at(cart.position);
        chunks.touch(chunk);
        if takes && self.mode_of(player) != GameMode::Creative {
            let held = slot.and_then(|s| self.inventory(player).own.get_mut(s));
            if let Some(held) = held {
                *held = held.take().and_then(|s| s.with_count(s.count - 1));
                self.show_window(player);
            }
        }
    }

    /// Whether the player stands in the world of the cart, near enough to use it.
    pub(crate) fn cart_in_reach(&self, player: EntityId, world: &str, number: u64) -> bool {
        let same = self.members.get(&player).is_some_and(|w| w == world);
        let cart = self.chunks.get(world).and_then(|c| c.carts.get(number));
        same && cart.is_some_and(|c| self.reaches_cart(player, c))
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
        // A creative hit takes a TNT cart away as any other.
        let lit = breaks && mode != GameMode::Creative && cart.moves_hard();
        if lit {
            breaks = !matches!(cart.kind, CartKind::Tnt { .. });
        }
        let at = block_of(cart.position);
        let Some(chunks) = self.chunks.get_mut(&world) else {
            return;
        };
        chunks.touch(super::chunk_at(cart.position));
        if lit && matches!(cart.kind, CartKind::Tnt { .. }) {
            let changed = self.blocks.changed.entry(world.clone()).or_default();
            Editor::new(chunks, changed).wreck_tnt_cart(number, &mut cart, Some(player));
        }
        let drops = breaks && chunks.game_rules().bool(ENTITY_DROPS);
        let id = cart.kind.id();
        // Back in its place: a broken cart still has its loot to fill and its items to drop.
        chunks.carts.put(number, cart);
        self.keep_cart_changes(&world);
        if !breaks {
            return;
        }
        if drops {
            self.drop_contents(&world, number, at);
        }
        if let Some(chunks) = self.chunks.get_mut(&world) {
            chunks.carts.take(number);
        }
        if drops && mode != GameMode::Creative {
            self.drop_cart(&world, at, id);
        }
    }

    /// `Containers.dropContents`: what a cart held lies where it broke, also in creative.
    // ponytail: whole stacks, where vanilla splits them into heaps of 10 to 30. Upgrade path:
    // the random source of vanilla's drops.
    fn drop_contents(&mut self, world: &str, cart: u64, at: Pos) {
        self.unpack_cart_loot(world, cart);
        let held = self.chunks.get(world).and_then(|c| c.carts.get(cart));
        let held = held.filter(|c| c.holds().is_some());
        let data = held.map(|c| c.contents(&self.inventories.data));
        for (_, stack) in data.map(|d| d.items).unwrap_or_default() {
            self.drop_from_block(world, at, stack);
        }
    }

    fn drop_cart(&mut self, world: &str, at: Pos, item: &str) {
        let kind = self.inventories.data.table.get(item);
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
    pub(crate) fn used_cart(&mut self, player: EntityId, hotbar: u8, item: &str, creative: bool) {
        self.count(player, StatType::Used, item, 1);
        if !creative {
            self.inventory(player).use_one(hotbar);
            self.show_window(player);
        }
    }
}
