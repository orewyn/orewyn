//! What a player does to a cart: putting one on a rail with the item, using it, hitting it and
//! walking into it.

use orewyn_shared::world::CartKind;
use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::physics::Aabb;

use super::{Cart, HEIGHT, WIDTH, rail};
use crate::kernel::inventory::Holding;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::vehicle::Harm;
use crate::model::statistics::StatType;
use crate::model::{GameMode, Hand};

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
        chunks.add_cart(position, kind);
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
        self.reaches_box(player, cart.position, WIDTH, HEIGHT)
    }

    /// Whether the eyes of the player are near enough to the box of an entity at `position`.
    pub(crate) fn reaches_box(
        &self,
        player: EntityId,
        position: [f64; 3],
        width: f64,
        height: f64,
    ) -> bool {
        self.reaches_box_within(REACH, player, position, width, height)
    }

    /// [`State::reaches_box`] for another reach than 3 blocks, such as creative's.
    pub(crate) fn reaches_box_within(
        &self,
        reach: f64,
        player: EntityId,
        position: [f64; 3],
        width: f64,
        height: f64,
    ) -> bool {
        let Some(at) = self.activity.positions.get(&player) else {
            return false;
        };
        let body = Aabb::of_entity(position, width, height);
        let eyes = [at.x, at.y + EYES, at.z];
        let away: f64 = (0..3)
            .map(|a| {
                let off = (body.min[a] - eyes[a]).max(eyes[a] - body.max[a]).max(0.0);
                off * off
            })
            .sum();
        away <= reach * reach
    }

    /// A player uses a cart with `hand`: its screen opens, or a furnace cart takes fuel. `queued`
    /// is the hotbar slot at the time of a use that waited for the plugins.
    pub(crate) fn use_cart(
        &mut self,
        player: EntityId,
        target: u64,
        hand: Hand,
        queued: Option<u8>,
    ) {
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
            CartKind::Chest | CartKind::Hopper { .. } => {
                self.open_vehicle(player, Holding::Cart(number));
            }
            CartKind::Furnace { .. } => {
                let selected = queued.unwrap_or_else(|| self.inventory(player).selected);
                let slot = match hand {
                    Hand::Main => 36 + usize::from(selected),
                    Hand::Off => 45,
                };
                self.stoke_cart(player, &world, number, slot);
            }
            CartKind::Plain | CartKind::Tnt { .. } => {}
        }
    }

    fn stoke_cart(&mut self, player: EntityId, world: &str, number: u64, slot: usize) {
        self.sync_held(player);
        let item = self
            .inventory(player)
            .own
            .get(slot)
            .and_then(Option::as_ref)
            .map(|s| s.kind.name.clone());
        let Some(p) = self.activity.positions.get(&player).copied() else {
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
            let held = self.inventory(player).own.get_mut(slot);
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

    fn attacks_cart(&self, player: EntityId, world: &str, number: u64) -> bool {
        let cart = self.chunks.get(world).and_then(|c| c.carts.get(number));
        cart.is_some_and(|c| {
            self.attack_reaches(player, Aabb::of_entity(c.position, WIDTH, HEIGHT))
        })
    }

    /// The attack packet on a cart, `since` ticks into the cooldown of the player.
    pub(crate) fn attack_cart(&mut self, player: EntityId, target: u64, since: Option<u64>) {
        let Some((world, number)) = self.cart_of(player, target) else {
            return;
        };
        let amount = self.blow_strength(player, since);
        if self.mode_of(player) == GameMode::Spectator || !self.attacks_cart(player, &world, number)
        {
            return;
        }
        self.damage_cart(&world, number, Harm::hit(amount, Some(player)));
    }

    /// Lets each player push the carts that they walk into.
    pub(crate) fn push_carts(&mut self) {
        let pushers: Vec<(String, [f64; 3], Aabb)> = self
            .players
            .values()
            .filter_map(|&player| {
                let world = self.members.get(&player)?;
                let p = self.activity.positions.get(&player)?;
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
