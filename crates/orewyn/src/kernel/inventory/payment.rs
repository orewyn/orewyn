//! The beacon's screen: what pays it, and the powers that a payment buys.

use crate::model::Effect;

use super::container::Kind;
use crate::kernel::beacons::powers;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// The table slot of the payment. Slot 0 holds what a station makes.
pub(super) const PAYMENT: usize = 1;

/// Vanilla's `#beacon_payment_items`.
pub(super) const PAYMENT_ITEMS: [&str; 5] = [
    "iron_ingot",
    "gold_ingot",
    "diamond",
    "emerald",
    "netherite_ingot",
];

impl State {
    /// Gives the open beacon the powers that a player chose, for the payment in its slot.
    /// Powers that the pyramid does not allow change nothing and cost nothing.
    pub(super) fn set_beacon(
        &mut self,
        player: EntityId,
        primary: Option<Effect>,
        secondary: Option<Effect>,
    ) {
        let Some(open) = self.inventory(player).open.clone() else {
            return;
        };
        if open.kind != Kind::Beacon || !self.still_valid(player, &open) {
            return;
        }
        let mut data = self.read_container(&open.world, open.used);
        let beacon = data.beacon.unwrap_or_default();
        let paid = self.inventory(player).table[PAYMENT].is_some();
        if !paid || !powers::allowed(primary, secondary, beacon.levels) {
            return;
        }
        data.beacon = Some(crate::model::item::BeaconData {
            primary,
            secondary,
            ..beacon
        });
        self.write_container(&open.world, open.used, Kind::Beacon, &data);
        self.inventory(player).table[PAYMENT] = None;
        self.select_beacon_power(&open.world, open.used);
        self.show_viewers(&open.world, open.used, None);
    }
}
