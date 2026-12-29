//! What the surroundings do to a player, one tick at a time: fire, lava, water, air, magma,
//! campfires, powder snow, cactus, wither roses, cauldrons, suffocation, the void and the world border. The numbers and
//! their order are vanilla's.

/// The most air a player holds, in ticks.
pub const MAX_AIR: i32 = 300;
/// Ticks in powder snow until a player is frozen through.
pub const MAX_FROZEN: i32 = 140;
/// The fire counter of a player that does not burn: it stands in fire this long before it
/// catches.
const FIRE_IMMUNE: i32 = -20;
const FIRE_SECONDS: i32 = 8 * 20;
const LAVA_SECONDS: i32 = 15 * 20;
/// The air at which a player takes a hit and starts to count again.
pub(crate) const DROWNS_AT: i32 = -20;

/// Where the body and the eyes of a player are.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent facts about the surroundings"
)]
pub struct Surroundings {
    /// Rain falls on the body.
    pub rain: bool,
    /// The body is in lava.
    pub lava: bool,
    /// The damage of the fire that the body is in: 1, or 2 for soul fire.
    pub fire: Option<f32>,
    /// The body touches water.
    pub water: bool,
    /// The eyes are under water, outside a bubble column.
    pub eyes_in_water: bool,
    /// An effect lets the player breathe there, so no air is lost.
    pub water_breathing: bool,
    /// An effect keeps the air as it is under water, where it would come back.
    pub holds_air: bool,
    /// The eyes are inside a block that suffocates.
    pub suffocating: bool,
    /// The feet are on a magma block, and nothing keeps them from its heat.
    pub magma: bool,
    /// The damage of the lit campfire that the body is in: 1, or 2 for a soul campfire.
    pub campfire: Option<f32>,
    /// The body touches a cactus.
    pub cactus: bool,
    /// The body is in a wither rose.
    pub wither_rose: bool,
    /// The cauldron whose water or powder snow the body is in.
    pub cauldron: Option<[i32; 3]>,
    /// The body is in powder snow.
    pub powder_snow: bool,
    /// Leather armour is worn, which keeps the cold out.
    pub warm: bool,
    /// The feet are more than 64 blocks under the world.
    pub below_world: bool,
    /// The harm of the world border to a player this far past it.
    pub border: Option<f32>,
}

/// A hit by the surroundings: the damage type and the amount.
pub type Harm = (&'static str, f32);

/// What a player carries from one tick to the next.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Exposure {
    /// Air left, in ticks.
    pub air: i32,
    /// The most air it holds.
    pub max_air: i32,
    /// Ticks left on fire; negative while fire has not caught yet.
    pub fire: i32,
    /// Ticks of cold taken up.
    pub frozen: i32,
    /// Blocks fallen since the player last stood or floated.
    pub fallen: f64,
    /// Where the fall that is under way started.
    pub fall_start: Option<[f64; 3]>,
    /// The wind burst that threw the player.
    pub blown_from: Option<Burst>,
}

/// A wind burst that threw a player.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Burst {
    /// Where the player stood. A fall counts only below this.
    pub from: [f64; 3],
    /// The tick until which a landing does not end that.
    pub until: u64,
    /// The type of what set it off.
    pub cause: &'static str,
    /// Whether a fall after it counts only from where it began.
    pub spares_fall: bool,
}

impl Default for Exposure {
    fn default() -> Self {
        Self {
            air: MAX_AIR,
            max_air: MAX_AIR,
            fire: FIRE_IMMUNE,
            frozen: 0,
            fallen: 0.0,
            fall_start: None,
            blown_from: None,
        }
    }
}

impl Exposure {
    /// One that holds up to `max_air` and has all of it.
    #[must_use]
    pub fn holding(max_air: i32) -> Self {
        Self {
            air: max_air,
            max_air,
            ..Self::default()
        }
    }

    /// Whether flames show on the player.
    #[must_use]
    pub fn burning(&self) -> bool {
        self.fire > 0
    }

    /// One tick of a player. `age` counts the ticks of the world. Returns the hits in
    /// vanilla's order.
    pub fn tick(&mut self, at: &Surroundings, age: u64) -> Vec<Harm> {
        self.tick_as(at, age, FIRE_IMMUNE)
    }

    /// One tick of anything that stands `immune` ticks, as a negative count, in fire before
    /// it catches.
    pub fn tick_as(&mut self, at: &Surroundings, age: u64, immune: i32) -> Vec<Harm> {
        let mut harms = Vec::new();
        if self.fire > 0 {
            if self.fire % 20 == 0 && !at.lava {
                harms.push(("on_fire", 1.0));
            }
            self.fire -= 1;
        }
        if at.below_world {
            harms.push(("out_of_world", 4.0));
        }
        if at.suffocating {
            harms.push(("in_wall", 1.0));
        } else if let Some(damage) = at.border {
            harms.push(("outside_border", damage));
        }
        self.breathe(at, &mut harms);
        self.burn(at, age, immune, &mut harms);
        if at.magma {
            harms.push(("hot_floor", 1.0));
        }
        if let Some(damage) = at.campfire {
            harms.push(("campfire", damage));
        }
        if at.cactus {
            harms.push(("cactus", 1.0));
        }
        self.freeze(at, age, &mut harms);
        harms
    }

    fn breathe(&mut self, at: &Surroundings, harms: &mut Vec<Harm>) {
        if at.eyes_in_water && !at.water_breathing {
            self.air -= 1;
            if self.air <= DROWNS_AT {
                self.air = 0;
                harms.push(("drown", 2.0));
            }
        } else if !(at.eyes_in_water && at.holds_air) {
            self.air = (self.air + 4).min(self.max_air);
        }
    }

    fn burn(&mut self, at: &Surroundings, age: u64, immune: i32, harms: &mut Vec<Harm>) {
        if let Some(damage) = at.fire {
            // A burning player gains one or two ticks, so the counter drifts and the burn
            // does not fall due in every tick in the fire.
            self.fire += if self.fire < 0 { 1 } else { extra(age) };
            if self.fire >= 0 {
                self.fire = self.fire.max(FIRE_SECONDS);
            }
            harms.push(("in_fire", damage));
        }
        if at.lava {
            self.fire = self.fire.max(LAVA_SECONDS);
            harms.push(("lava", 4.0));
        }
        if at.water || at.rain || at.powder_snow || at.cauldron.is_some() {
            self.fire = self.fire.min(0);
        }
        if at.fire.is_none() && !at.lava && self.fire <= 0 {
            self.fire = immune;
        }
    }

    fn freeze(&mut self, at: &Surroundings, age: u64, harms: &mut Vec<Harm>) {
        let cold = at.powder_snow && !at.warm && self.fire <= 0;
        self.frozen = if cold {
            (self.frozen + 1).min(MAX_FROZEN)
        } else {
            (self.frozen - 2).max(0)
        };
        if self.frozen == MAX_FROZEN && !at.warm && age.is_multiple_of(40) {
            harms.push(("freeze", 1.0));
        }
    }
}

/// One or two, as vanilla draws it: here from the age of the world, so a replay agrees.
fn extra(age: u64) -> i32 {
    1 + i32::from(age.wrapping_mul(0x9E37_79B9_7F4A_7C15).leading_zeros() == 0)
}

#[cfg(test)]
mod tests;
