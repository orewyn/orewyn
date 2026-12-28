//! What a mob of a provider is as a mount. The client of the rider who steers moves it, and
//! the core takes the rider along and checks the moves
//! ([ADR-0736](../../../../../docs/adr/ADR-0736-the-provider-of-mobs-says-how-they-are-ridden.md)).

use alloc::string::String;

use super::attributes::FASTEST;

/// The most riders that one mount carries.
const MOST_SEATS: u8 = 4;
/// The longest item name.
const LONGEST: usize = 256;

/// How a mob of a type is ridden.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Mount {
    /// The riders that it carries, 1 to 4. The first one steers.
    pub seats: u8,
    /// The item that saddles it, as `namespace:name`. A player gets on only when it has it.
    /// `None` is for one that needs none.
    pub saddle: Option<String>,
    /// The item that the rider who steers must hold, as `namespace:name`.
    pub steer: Option<String>,
    /// Its `movement_speed`, which the client of the rider who steers moves it by.
    pub speed: f64,
    /// Its `jump_strength`, in blocks a tick.
    pub jump: f64,
    /// Its `flying_speed`, for a mount that flies.
    pub flight: Option<f64>,
    /// It is tamed by riding, as a horse. A player gets on without the saddle, but then does
    /// not steer. It takes no saddle until it has an owner.
    pub breaks_in: bool,
}

impl Mount {
    /// Whether every number and name is one that the core takes.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        let fits = |name: &Option<String>| {
            name.as_deref()
                .is_none_or(|n| !n.is_empty() && n.len() <= LONGEST)
        };
        let speeds = [self.speed, self.jump, self.flight.unwrap_or(0.0)];
        (1..=MOST_SEATS).contains(&self.seats)
            && speeds.iter().all(|v| (0.0..=FASTEST).contains(v))
            && fits(&self.saddle)
            && fits(&self.steer)
    }
}
