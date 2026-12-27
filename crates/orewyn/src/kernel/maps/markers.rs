//! Where a marker stands on a map, as vanilla's `calculateDecorationLocationAndType`.

use crate::model::map::{MapBanner, MapData, Marker};

/// Half the pixels that a marker's position counts from the middle.
const HALF: f32 = 63.0;
/// How far off a player is still shown as off the map, in pixels.
const OFF_MAP: f32 = 320.0;

pub(super) const PLAYER: &str = "minecraft:player";
pub(super) const OFF: &str = "minecraft:player_off_map";
pub(super) const LIMITS: &str = "minecraft:player_off_limits";
pub(super) const FRAME: &str = "minecraft:frame";

/// Something to mark: a block position and the direction it looks.
#[derive(Debug, Clone, Copy)]
pub(super) struct Spot {
    pub x: f64,
    pub z: f64,
    /// Degrees from south.
    pub yaw: f64,
}

/// The pixels from the middle of `map` to `spot`, west to east and north to south.
fn offset(map: &MapData, spot: Spot) -> [f32; 2] {
    let size = f32::from(1_u8 << map.scale);
    let [x, z] = map.center;
    #[allow(
        clippy::cast_possible_truncation,
        reason = "vanilla computes in floats"
    )]
    let along = |at: f64, middle: i32| (at - f64::from(middle)) as f32 / size;
    [along(spot.x, x), along(spot.z, z)]
}

fn coordinate(at: f32) -> i8 {
    if at <= -HALF {
        return i8::MIN;
    }
    if at >= HALF {
        return i8::MAX;
    }
    #[allow(clippy::cast_possible_truncation, reason = "within -126 to 126")]
    let at = (f64::from(at) * 2.0 + 0.5) as i8;
    at
}

/// The sixteenth of a turn that `yaw` points at. In the Nether, the marker spins instead.
fn rotation(map: &MapData, yaw: f64, time: u64) -> i8 {
    let turn = if map.dimension == "minecraft:the_nether" {
        #[allow(clippy::cast_possible_truncation, reason = "Java's long to int")]
        let step = (time / 10) as i32;
        let spun = step
            .wrapping_mul(step)
            .wrapping_mul(34_187_121)
            .wrapping_add(step.wrapping_mul(121));
        (spun >> 15) & 15
    } else {
        let rounded = if yaw < 0.0 { yaw - 8.0 } else { yaw + 8.0 };
        #[allow(clippy::cast_possible_truncation, reason = "Java's double to int")]
        let turn = (rounded * 16.0 / 360.0) as i32;
        turn
    };
    #[allow(clippy::cast_possible_truncation, reason = "Java's int to byte")]
    let turn = turn as i8;
    turn
}

/// The type of a player's marker, which changes off the map; `None` if it is not shown.
pub(super) fn player_kind(map: &MapData, spot: Spot) -> Option<&'static str> {
    let [x, z] = offset(map, spot);
    if x.abs() <= HALF && z.abs() <= HALF {
        Some(PLAYER)
    } else if x.abs() < OFF_MAP && z.abs() < OFF_MAP {
        Some(OFF)
    } else {
        map.unlimited.then_some(LIMITS)
    }
}

/// The marker of type `id` at `spot`.
pub(super) fn marker(map: &MapData, id: i32, spot: Spot, time: u64) -> Marker {
    let [x, z] = offset(map, spot);
    Marker {
        kind: id,
        x: coordinate(x),
        z: coordinate(z),
        rotation: rotation(map, spot.yaw, time),
        name: None,
    }
}

/// Whether a marker that is not a player's is shown.
pub(super) fn shown(map: &MapData, spot: Spot) -> bool {
    let [x, z] = offset(map, spot);
    map.unlimited || (x.abs() <= HALF && z.abs() <= HALF)
}

/// Where the marker of a banner stands, and its type.
///
/// `ponytail:` a marked banner stays when its block is broken. Upgrade path: mark and
/// unmark banners by using a map on them, and drop the marks of broken ones.
pub(super) fn of_banner(banner: &MapBanner) -> (String, Spot) {
    let [x, _, z] = banner.pos;
    let spot = Spot {
        x: x.into(),
        z: z.into(),
        yaw: 180.0,
    };
    (format!("minecraft:banner_{}", banner.color), spot)
}

#[cfg(test)]
mod tests;
