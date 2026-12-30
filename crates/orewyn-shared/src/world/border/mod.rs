//! The world border: a square that can shrink or grow over ticks, what is inside it, and the harm
//! it does outside.

use crate::world::Vec3;

mod bounds;
mod settings;

pub use bounds::Bounds;
pub use settings::{BorderSettings, SettingsError};

/// The widest border, and the width of a new world's.
pub const MAX_SIZE: f64 = 59_999_968.0;
/// The farthest a centre can be from zero on each axis.
pub const MAX_CENTER: f64 = 29_999_984.0;
/// `max-world-size` of the vanilla server: no bound goes beyond it.
const ABSOLUTE_MAX: f64 = 29_999_984.0;

/// Which way the border moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// Its size holds.
    Stationary,
    /// It is closing in.
    Shrinking,
    /// It is opening out.
    Growing,
}

/// A change of size over ticks.
#[cfg_attr(feature = "report", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq)]
struct Lerp {
    from: f64,
    to: f64,
    /// Ticks of the whole change and ticks left of it.
    duration: f64,
    remaining: i64,
    /// The size a tick ago, which the bounds are taken from.
    previous: f64,
}

/// The world border of one dimension.
#[cfg_attr(feature = "report", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Border {
    center_x: f64,
    center_z: f64,
    size: f64,
    lerp: Option<Lerp>,
    /// Damage for each block beyond the safe zone, each tick it is applied.
    pub damage_per_block: f64,
    /// How far outside the border is still safe, in blocks.
    pub safe_zone: f64,
    /// The distance, in blocks, at which the client warns.
    pub warning_blocks: i32,
    /// The time, in the units vanilla sends, for which the client warns ahead
    /// of a moving border.
    pub warning_time: i32,
}

impl Default for Border {
    fn default() -> Self {
        Self {
            center_x: 0.0,
            center_z: 0.0,
            size: MAX_SIZE,
            lerp: None,
            damage_per_block: 0.2,
            safe_zone: 5.0,
            warning_blocks: 5,
            warning_time: 300,
        }
    }
}

impl Border {
    /// The centre. `y` is 0.
    #[must_use]
    pub fn center(&self) -> Vec3 {
        Vec3::new(self.center_x, 0.0, self.center_z)
    }

    /// Moves the centre.
    pub fn set_center(&mut self, x: f64, z: f64) {
        self.center_x = x;
        self.center_z = z;
    }

    /// The width of the square now.
    #[must_use]
    pub fn size(&self) -> f64 {
        self.size
    }

    /// Sets the width at once, and ends any change under way.
    pub fn set_size(&mut self, size: f64) {
        self.size = size;
        self.lerp = None;
    }

    /// Changes the width from `from` to `to` over `ticks` ticks.
    #[expect(clippy::float_cmp, reason = "vanilla compares the two sizes exactly")]
    pub fn lerp_size(&mut self, from: f64, to: f64, ticks: i64) {
        if from == to {
            return self.set_size(to);
        }
        let duration = ticks_to_f64(ticks);
        let mut lerp = Lerp {
            from,
            to,
            duration,
            remaining: ticks,
            previous: 0.0,
        };
        self.size = lerp.size_now();
        lerp.previous = self.size;
        self.lerp = Some(lerp);
    }

    /// One tick of a moving border.
    pub fn tick(&mut self) {
        let Some(lerp) = &mut self.lerp else { return };
        lerp.remaining = lerp.remaining.saturating_sub(1);
        lerp.previous = self.size;
        self.size = lerp.size_now();
        if lerp.remaining <= 0 {
            self.size = lerp.to;
            self.lerp = None;
        }
    }

    /// Which way the border moves.
    #[must_use]
    pub fn status(&self) -> Status {
        match self.lerp {
            None => Status::Stationary,
            Some(l) if l.to < l.from => Status::Shrinking,
            Some(_) => Status::Growing,
        }
    }

    /// Ticks until a change ends. The value is 0 if the size holds.
    #[must_use]
    pub fn lerp_time(&self) -> i64 {
        self.lerp.map_or(0, |l| l.remaining)
    }

    /// The width that a change ends at. It is the width now if the size holds.
    #[must_use]
    pub fn lerp_target(&self) -> f64 {
        self.lerp.map_or(self.size, |l| l.to)
    }
}

impl Lerp {
    fn size_now(&self) -> f64 {
        let progress = (self.duration - ticks_to_f64(self.remaining)) / self.duration;
        // A change of no ticks gives NaN here, which ends at the target.
        if progress < 1.0 {
            self.from + progress * (self.to - self.from)
        } else {
            self.to
        }
    }
}

#[expect(clippy::cast_precision_loss, reason = "Java's long to double")]
fn ticks_to_f64(ticks: i64) -> f64 {
    ticks as f64
}

#[cfg(test)]
mod tests;
