//! What each kind of minecart does beside the ride that they share: its speed and drag, what an
//! activator rail does to it, its fuel and its slots
//! (`MinecartFurnace`, `MinecartHopper`, `AbstractMinecartContainer`).

use orewyn_shared::world::CartKind;

use super::Cart;
use crate::kernel::inventory::container::Kind;
use crate::kernel::inventory::signal::fill_signal;
use crate::kernel::vehicle::cargo;
use crate::model::item::{ContainerData, ItemData};

/// What an item of fuel adds to a furnace cart, in ticks, and the most that it holds.
const FUEL_PER_ITEM: i16 = 3600;
const MOST_FUEL: i16 = 32_000;
/// The items of the tag `furnace_minecart_fuel`.
// ponytail: the tag as vanilla ships it. Upgrade path: item tags of datapacks.
const FUELS: [&str; 2] = ["minecraft:coal", "minecraft:charcoal"];

/// What vanilla keeps of the speed of an empty plain or furnace cart on a rail each tick.
const SLOW: f64 = 0.96;
/// The square of the push below which a furnace cart does not drive.
const PUSHING: f64 = 1.0e-7;

impl Cart {
    /// The screen and slots of a cart that holds items.
    pub(crate) const fn holds(&self) -> Option<Kind> {
        match self.kind {
            CartKind::Chest => Some(Kind::Rows("minecraft:chest_minecart")),
            CartKind::Hopper { .. } => Some(Kind::Hopper),
            CartKind::Plain
            | CartKind::Command
            | CartKind::Spawner
            | CartKind::Furnace { .. }
            | CartKind::Tnt { .. } => None,
        }
    }

    pub(crate) fn contents(&self, items: &ItemData) -> ContainerData {
        cargo::contents(&self.nbt, items)
    }

    /// Keeps new contents.
    pub(crate) fn set_contents(&mut self, items: &ItemData, data: &ContainerData) {
        if let Some((entity, _)) = self.holds().and_then(Kind::entity) {
            cargo::set_contents(&mut self.nbt, items, entity, data);
        }
    }

    /// Takes the loot table that still has to fill the slots: its name and seed.
    pub(crate) fn take_loot(&mut self, items: &ItemData) -> Option<(String, i64)> {
        cargo::take_loot(&mut self.nbt, items)
    }

    /// The signal of its slots, or of its command. `None` for a cart with neither.
    pub(crate) fn signal(&self, items: Option<&ItemData>) -> Option<u8> {
        if self.kind == CartKind::Command {
            let format = items.and_then(|i| i.format.as_ref());
            return Some(format.map_or(0, |f| f.success_count(&self.nbt)));
        }
        let (_, size) = self.holds()?.entity()?;
        let held = items.map(|i| self.contents(i).items).unwrap_or_default();
        Some(fill_signal(held.iter().map(|i| &i.1), usize::from(size)))
    }

    /// The top speed, from that of a plain cart.
    pub(super) fn max_speed(&self, water: bool) -> f64 {
        let plain: f64 = if water { 0.2 } else { 0.4 };
        match self.kind {
            CartKind::Furnace { .. } => plain * if water { 0.75 } else { 0.5 },
            _ => plain,
        }
    }

    /// The slowdown on a rail.
    pub(super) fn slow(&mut self, water: bool, items: Option<&ItemData>) {
        let [vx, vy, vz] = self.velocity;
        let drag = |keep: f64| {
            let wet = if water { f64::from(0.95_f32) } else { 1.0 };
            [vx * keep * wet, 0.0, vz * keep * wet]
        };
        self.velocity = match self.kind {
            // An empty cart. What a rider changes of it is for the plugin that rides carts.
            CartKind::Plain | CartKind::Command | CartKind::Spawner | CartKind::Tnt { .. } => {
                drag(SLOW)
            }
            CartKind::Chest | CartKind::Hopper { .. } => {
                let keep = f64::from(self.container_drag(water, items));
                [vx * keep, 0.0, vz * keep]
            }
            CartKind::Furnace { fuel, mut push } => {
                let next = if square(push.into()) > PUSHING {
                    push = turned(push.into(), [vx, vy, vz]).into();
                    self.kind = CartKind::Furnace { fuel, push };
                    let driven = [vx * 0.8 + push.x, 0.0, vz * 0.8 + push.z];
                    let wet = if water { 0.1 } else { 1.0 };
                    driven.map(|v| v * wet)
                } else {
                    [vx * 0.98, 0.0, vz * 0.98]
                };
                next.map(|v| v * SLOW * if water { f64::from(0.95_f32) } else { 1.0 })
            }
        };
    }

    /// A fuller container cart slows more; one that waits for its loot counts as empty. In
    /// `float`, as vanilla computes it.
    fn container_drag(&self, water: bool, items: Option<&ItemData>) -> f32 {
        let format = items.and_then(|i| i.format.as_ref());
        let waits = format.is_some_and(|f| f.has_loot(&self.nbt));
        let mut keep = 0.98_f32;
        if !waits && let Some(signal) = self.signal(items) {
            keep += f32::from(15 - signal) * 0.001;
        }
        if water { keep * 0.95 } else { keep }
    }

    /// What activation does to a hopper cart: a powered activator rail stops it.
    pub(super) fn activate(&mut self, powered: bool) {
        if let CartKind::Hopper { enabled } = &mut self.kind {
            *enabled = !powered;
        }
    }

    /// Burns a tick of fuel, after the cart moved.
    pub(super) fn burn(&mut self) {
        if let CartKind::Furnace { fuel, push } = &mut self.kind {
            let burned = *fuel > 0;
            *fuel = fuel.saturating_sub(1).max(0);
            if *fuel == 0 {
                *push = [0.0; 3].into();
                self.wobble.changed |= burned;
            }
        }
    }

    /// A player at `from` uses the item on a furnace cart: fuel drives it away from the player, and
    /// another item only turns a cart that has fuel. Returns whether the item was taken.
    pub(crate) fn stoke(&mut self, item: Option<&str>, [x, _, z]: [f64; 3]) -> bool {
        let CartKind::Furnace { mut fuel, mut push } = self.kind else {
            return false;
        };
        let takes = item.is_some_and(|i| FUELS.contains(&i)) && fuel <= MOST_FUEL - FUEL_PER_ITEM;
        if takes {
            self.wobble.changed |= fuel == 0;
            fuel += FUEL_PER_ITEM;
        }
        if fuel > 0 {
            push = [self.position[0] - x, 0.0, self.position[2] - z].into();
        }
        self.kind = CartKind::Furnace { fuel, push };
        takes
    }
}

fn square(v: [f64; 3]) -> f64 {
    v[0] * v[0] + v[1] * v[1] + v[2] * v[2]
}

/// The push keeps its length and turns along the motion.
fn turned(push: [f64; 3], motion: [f64; 3]) -> [f64; 3] {
    let level = |v: [f64; 3]| v[0] * v[0] + v[2] * v[2];
    if level(push) <= 1.0e-4 || level(motion) <= 0.001 {
        return push;
    }
    let dot = push[0] * motion[0] + push[1] * motion[1] + push[2] * motion[2];
    let onto = motion.map(|v| v * dot * (1.0 / square(motion)));
    let length = square(onto).sqrt();
    // A vector this short has no direction.
    if length < f64::from(1.0e-5_f32) {
        return [0.0; 3];
    }
    let scale = square(push).sqrt();
    onto.map(|v| v / length * scale)
}
