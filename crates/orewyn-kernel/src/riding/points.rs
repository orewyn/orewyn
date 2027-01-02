//! Where the feet of a rider are on its vehicle, as the attachment points of vanilla say: the
//! seat of the vehicle, less what lowers the rider
//! ([riding](../../../../docs/design/riding.md#seats)).

mod table;
#[cfg(test)]
mod tests;

use table::{ADULTS, ANIMALS, BABIES, Row};

/// What lowers a player in its seat.
const PLAYER_DROP: f64 = 0.6;
/// The top of a minecart's seat.
const CART_SEAT: f64 = 0.1875;
/// How far the points of a happy ghast are from its middle, grown and baby.
const GHAST_SEATS: [f64; 2] = [1.7, 0.403_75];

/// An entity as the seats need it.
#[derive(Debug, Clone, Copy)]
pub(super) struct Build<'a> {
    /// The type without `minecraft:`.
    pub name: &'a str,
    pub baby: bool,
    /// How large it is against the grown one of the smallest size.
    pub scale: f64,
    pub width: f64,
    pub height: f64,
}

/// What carries the rider.
#[derive(Debug, Clone, Copy)]
pub(super) enum Carrier<'a> {
    /// A living entity, a player, a placed entity or whatever else carries at its top.
    Body(Build<'a>),
    /// A camel of either kind, which may sit.
    Camel {
        baby: bool,
        sits: bool,
    },
    /// A boat or raft.
    Boat {
        raft: bool,
        chest: bool,
    },
    Minecart,
}

/// The seat of one rider: its number, and how many ride.
#[derive(Debug, Clone, Copy)]
pub(super) struct Seat {
    pub index: usize,
    pub aboard: usize,
}

/// Where the feet of `rider` are, from the foot of a vehicle that looks by `yaw`. A rider
/// that is no entity of a known type, such as a cart on something, has none.
pub(super) fn feet(
    carrier: Carrier<'_>,
    rider: Option<Build<'_>>,
    seat: Seat,
    yaw: f32,
) -> [f64; 3] {
    let animal = rider.is_some_and(|r| is_animal(r.name));
    let villager = rider.is_some_and(|r| matches!(r.name, "villager" | "wandering_trader"));
    let [mut x, mut y, mut z] = match carrier {
        Carrier::Body(build) => body_seat(build, seat.index),
        Carrier::Camel { baby, sits } => camel_seat(baby, sits, seat, animal),
        Carrier::Boat { raft, chest } => boat_seat(raft, chest, seat, animal),
        Carrier::Minecart => [0.0, if villager { 0.0 } else { CART_SEAT }, 0.0],
    };
    let (sin, cos) = f64::from(yaw).to_radians().sin_cos();
    [x, z] = [x.mul_add(cos, -z * sin), z.mul_add(cos, x * sin)];
    if let Some(rider) = rider {
        y -= drop_of(rider, carrier);
    }
    [x, y, z]
}

/// Whether the type is an `Animal` of vanilla.
pub(super) fn is_animal(name: &str) -> bool {
    ANIMALS.binary_search(&name).is_ok()
}

fn row<'a>(rows: &'a [Row], name: &str) -> Option<&'a Row> {
    let at = rows.binary_search_by_key(&name, |row| row.0).ok()?;
    rows.get(at)
}

/// The row of `build`, and what it must be scaled by.
fn row_of(build: Build<'_>) -> (Option<&'static Row>, f64) {
    let own = row(BABIES, build.name).filter(|_| build.baby);
    match own {
        Some(own) => (Some(own), 1.0),
        None => (row(ADULTS, build.name), build.scale),
    }
}

fn body_seat(build: Build<'_>, index: usize) -> [f64; 3] {
    match build.name {
        "happy_ghast" => {
            let out = GHAST_SEATS[usize::from(build.baby)];
            let [x, z] = [[0.0, out], [-out, 0.0], [0.0, -out], [out, 0.0]][index.min(3)];
            // A baby is smaller than half a grown one.
            [x, if build.baby { 0.95 } else { build.height }, z]
        }
        // The top of a cube is a little below that of its box.
        "slime" | "magma_cube" | "sulfur_cube" => {
            [0.0, build.height - 0.015_625 * build.scale, 0.0]
        }
        _ => match row_of(build) {
            (Some(&(_, y, z, _)), scale) => [0.0, y * scale, z * scale],
            (None, _) => [0.0, build.height, 0.0],
        },
    }
}

/// `ponytail:` a camel that sits down or gets up is taken as already there, where vanilla
/// moves the seat over two seconds. Upgrade path: its formula of the time since the change.
fn camel_seat(baby: bool, sits: bool, seat: Seat, animal: bool) -> [f64; 3] {
    let scale = if baby { 0.6 } else { 1.0 };
    let height = match (baby, sits) {
        (false, false) => 2.375,
        (false, true) => 0.945,
        (true, false) => 1.4,
        (true, true) => 0.425,
    };
    let mut y = height - if baby { 0.093_75 } else { 0.375 };
    if sits {
        y += 0.2 * scale;
    }
    let mut ahead = 0.5;
    if seat.aboard > 1 {
        if seat.index > 0 {
            ahead = -0.7;
        }
        if animal {
            ahead += 0.2;
        }
    }
    [0.0, y, ahead * scale]
}

fn boat_seat(raft: bool, chest: bool, seat: Seat, animal: bool) -> [f64; 3] {
    let height = crate::kernel::boat::HEIGHT;
    let y = if raft {
        height * f64::from(0.888_888_9_f32)
    } else {
        height / 3.0
    };
    let mut ahead = match (seat.aboard, seat.index) {
        (2.., 0) => 0.2_f32,
        (2.., _) => -0.6,
        _ if chest => 0.15,
        _ => 0.0,
    };
    if seat.aboard > 1 && animal {
        ahead += 0.2;
    }
    [0.0, y, f64::from(ahead)]
}

/// What lowers `rider` in its seat on `carrier`.
fn drop_of(rider: Build<'_>, carrier: Carrier<'_>) -> f64 {
    let narrow = match carrier {
        Carrier::Body(build) => build.width <= rider.width,
        _ => false,
    };
    match rider.name {
        "player" => PLAYER_DROP,
        // A spider on a narrow vehicle sits on it, not in it.
        "spider" if narrow => 0.3125 * rider.scale,
        "cave_spider" if narrow => 0.218_75 * rider.scale,
        _ => match row_of(rider) {
            (Some(&(.., drop)), scale) => drop * scale,
            (None, _) => 0.0,
        },
    }
}
