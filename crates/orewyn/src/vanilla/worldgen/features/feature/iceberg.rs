//! `iceberg`.

use serde_json::Value;

mod blocks;
mod cut;

use super::Ctx;
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::features::blockset::parse_state;
use crate::vanilla::worldgen::features::library::Library;
use crate::vanilla::worldgen::features::registry::State;
use crate::vanilla::worldgen::random::RandomSource;

/// The sea level of the overworld.
const SEA_LEVEL: i32 = 63;

/// The config of `iceberg`.
pub struct Iceberg {
    state: State,
}

/// What the first draws decide about one berg.
struct Berg {
    origin: [i32; 3],
    ellipse: bool,
    /// The half axes and angle of an elliptic berg.
    a: i32,
    c: i32,
    angle: f64,
    /// Heights above and below the water.
    over: i32,
    under: i32,
    width: i32,
    snow_on_top: bool,
}

impl Berg {
    fn draw(ctx: &mut Ctx, origin: [i32; 3]) -> Self {
        let random = &mut *ctx.random;
        let snow_on_top = random.next_double() > 0.7;
        let angle = random.next_double() * 2.0 * std::f64::consts::PI;
        let a = 11 - random.next_int_bounded(5);
        let c = 3 + random.next_int_bounded(3);
        let ellipse = random.next_double() > 0.7;
        let mut over = if ellipse {
            random.next_int_bounded(6) + 6
        } else {
            random.next_int_bounded(15) + 3
        };
        if !ellipse && random.next_double() > 0.9 {
            over += random.next_int_bounded(19) + 7;
        }
        let under = (over + random.next_int_bounded(11)).min(18);
        let width = (over + random.next_int_bounded(7) - random.next_int_bounded(5)).min(11);
        Self {
            origin: [origin[0], SEA_LEVEL, origin[2]],
            ellipse,
            a,
            c,
            angle,
            over,
            under,
            width,
            snow_on_top,
        }
    }
}

impl Iceberg {
    pub(super) fn parse(lib: &Library, v: &Value) -> Result<Self, DataError> {
        Ok(Self {
            state: parse_state(&lib.shared.registry, &v["state"])?,
        })
    }

    pub(super) fn place(&self, ctx: &mut Ctx, origin: [i32; 3]) -> bool {
        let berg = Berg::draw(ctx, origin);
        self.body(ctx, &berg);
        Self::smooth(ctx, &berg);
        self.keel(ctx, &berg);
        let cut = if berg.ellipse {
            ctx.random.next_double() > 0.1
        } else {
            ctx.random.next_double() > 0.7
        };
        if cut {
            cut::cut_out(ctx, &berg);
        }
        true
    }
}
