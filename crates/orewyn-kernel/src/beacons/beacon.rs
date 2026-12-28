//! The beacon: its pyramid, its beam and the effects of its powers.

use orewyn_shared::world::behaviour::{BlockView, Pos};

use super::powers;
use crate::kernel::inventory::container::Kind;
use crate::kernel::tick::State;
use crate::model::Deed;
use crate::model::item::BeaconData;
use orewyn_contracts::BlockHook;

/// Vanilla looks at the pyramid and gives the effects this often.
const EVERY: u64 = 80;
/// The most layers that count.
const LAYERS: u8 = 4;
/// Light dampening from which a block stops the beam.
const OPAQUE: u8 = 15;
/// Vanilla's `#beacon_base_blocks`.
const BASE: [&str; 5] = [
    "minecraft:iron_block",
    "minecraft:gold_block",
    "minecraft:diamond_block",
    "minecraft:emerald_block",
    "minecraft:netherite_block",
];

impl State {
    /// One tick of the beacon at `pos`, which had `before` layers. Returns the layers it
    /// has now.
    pub(super) fn tick_beacon(&mut self, world: &str, pos: Pos, before: u8) -> u8 {
        if !self.tick.is_multiple_of(EVERY) {
            return before;
        }
        // A blocked beam gives nothing, and the pyramid is not looked at again.
        if !self.beam_reaches_sky(world, pos) {
            return before;
        }
        let levels = self.pyramid(world, pos);
        let mut data = self.read_container(world, pos);
        let beacon = data.beacon.unwrap_or_default();
        if beacon.levels != levels {
            data.beacon = Some(BeaconData { levels, ..beacon });
            self.write_container(world, pos, Kind::Beacon, &data);
            self.show_viewers(world, pos, None);
        }
        if levels > 0 {
            match self.station(world, pos, BlockHook::Beacon) {
                Some(owner) => self.claimed_beacon(world, pos, owner, levels, beacon),
                None => self.give_powers(world, pos, levels, beacon),
            }
            self.source_sound(world, pos, "beacon.ambient");
        }
        if levels > 0 && before == 0 {
            self.source_sound(world, pos, "beacon.activate");
            self.constructed(world, pos, levels);
        } else if levels == 0 && before > 0 {
            self.source_sound(world, pos, "beacon.deactivate");
        }
        levels
    }

    /// The sound of a new choice of powers, which only a beacon with a clear beam makes.
    pub(crate) fn select_beacon_power(&mut self, world: &str, pos: Pos) {
        if self.beam_reaches_sky(world, pos) {
            self.source_sound(world, pos, "beacon.power_select");
        }
    }

    /// Whether nothing above the beacon stops its light; bedrock does not.
    fn beam_reaches_sky(&self, world: &str, [x, y, z]: Pos) -> bool {
        let Some(chunks) = self.chunks.get(world) else {
            return false;
        };
        let (Some(registry), lighting) = (chunks.registry(), chunks.providers.lighting.as_ref())
        else {
            return false;
        };
        (y + 1..)
            .map_while(|y| chunks.state([x, y, z]))
            .all(|state| {
                lighting.is_none_or(|l| l.dampening(state) < OPAQUE)
                    || registry.block_name(state) == Some("minecraft:bedrock")
            })
    }

    /// The complete layers of base blocks under the beacon, from the top.
    fn pyramid(&self, world: &str, [x, y, z]: Pos) -> u8 {
        let Some(chunks) = self.chunks.get(world) else {
            return 0;
        };
        let Some(registry) = chunks.registry() else {
            return 0;
        };
        let base = |at: Pos| {
            let name = chunks.state(at).and_then(|s| registry.block_name(s));
            name.is_some_and(|n| BASE.contains(&n))
        };
        let complete = |layer: &u8| {
            let r = i32::from(*layer);
            (-r..=r).all(|dx| (-r..=r).all(|dz| base([x + dx, y - r, z + dz])))
        };
        (1..=LAYERS).take_while(complete).last().unwrap_or(0)
    }

    /// Gives the effects to the players within ten blocks for each layer and ten more, as
    /// high up as they are.
    fn give_powers(&mut self, world: &str, pos: Pos, levels: u8, beacon: BeaconData) {
        let effects = powers::effects(levels, beacon.primary, beacon.secondary);
        if effects.is_empty() {
            return;
        }
        let range = f64::from(levels) * 10.0 + 10.0;
        let [x, y, z] = pos.map(f64::from);
        let low = [x - range, y - range, z - range];
        let high = [x + 1.0 + range, f64::INFINITY, z + 1.0 + range];
        for player in self.players_in(world, low, high) {
            for effect in &effects {
                self.give_effect_to(player, effect.clone());
            }
        }
    }

    /// Tells the advancements of the players near a pyramid that has just begun to shine.
    fn constructed(&mut self, world: &str, pos: Pos, levels: u8) {
        let [x, y, z] = pos.map(f64::from);
        let low = [x - 10.0, y - 9.0, z - 10.0];
        let high = [x + 10.0, y + 5.0, z + 10.0];
        for player in self.players_in(world, low, high) {
            self.deed(player, || Deed::ConstructBeacon(levels));
        }
    }
}
