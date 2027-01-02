//! Where a rider stands once it got off, by the rule of vanilla for its vehicle
//! ([riding](../../../../docs/design/riding.md#getting-off)).

use orewyn_shared::world::physics::Aabb;

#[cfg(test)]
mod tests;
mod turns;

use turns::{around, clockwise, escape, facing};

/// What the rules read of the blocks around a vehicle.
pub(super) trait Ground {
    /// The top of the shapes of the block at `pos`, from its foot. `climbable` counts the
    /// shape of a block that is climbed as none.
    fn top(&self, pos: [i32; 3], climbed_counts: bool) -> Option<f64>;
    /// Whether `body` touches no block.
    fn free(&self, body: Aabb) -> bool;
    fn water(&self, pos: [i32; 3]) -> bool;
    fn lava(&self, pos: [i32; 3]) -> bool;
}

/// The rule of a vehicle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Rule {
    Boat,
    Minecart {
        flipped: bool,
    },
    /// Horses and what is ridden as they are: to the side of the main hand, then the other.
    Horse,
    Strider,
    /// Every other animal: around the way it faces.
    Animal,
    /// On top of it.
    Top,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Vehicle {
    pub rule: Rule,
    pub position: [f64; 3],
    pub width: f64,
    pub height: f64,
    pub yaw: f32,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Leaver {
    pub width: f64,
    /// The width and height of each pose that it may get off in, the best first.
    pub poses: &'static [[f64; 2]],
    /// The height of one that has no poses of its own.
    pub height: f64,
    pub yaw: f32,
    pub left_handed: bool,
}

/// The poses of a player: standing, sneaking and swimming.
pub(super) const PLAYER_POSES: &[[f64; 2]] = &[[0.6, 1.8], [0.6, 1.5], [0.6, 0.6]];

impl Leaver {
    fn poses(&self) -> impl Iterator<Item = [f64; 2]> {
        let own = [self.width, self.height];
        let own = self.poses.is_empty().then_some(own);
        self.poses.iter().copied().chain(own)
    }
}

/// Where `rider` stands after it got off `vehicle`.
pub(super) fn spot(ground: &dyn Ground, vehicle: Vehicle, rider: Leaver) -> [f64; 3] {
    let [x, y, z] = vehicle.position;
    let found = match vehicle.rule {
        Rule::Boat => beside_boat(ground, vehicle, rider),
        Rule::Minecart { flipped } => {
            let forward = facing(vehicle.yaw);
            let forward = clockwise(if flipped {
                [-forward[0], -forward[1]]
            } else {
                forward
            });
            beside_cart(ground, vehicle, rider, forward)
        }
        // A horse leaves its rider where the horse is, rather than on top.
        Rule::Horse => Some(beside_horse(ground, vehicle, rider).unwrap_or(vehicle.position)),
        Rule::Strider => beside_strider(ground, vehicle, rider),
        Rule::Animal => beside_animal(ground, vehicle, rider),
        Rule::Top => None,
    };
    found.unwrap_or([x, y + vehicle.height, z])
}

#[expect(clippy::cast_possible_truncation, reason = "a block of the world")]
fn block(value: f64) -> i32 {
    value.floor() as i32
}

/// The floor in the block at `pos`: the top of its shape, or of one below that reaches in.
fn floor(ground: &dyn Ground, [x, y, z]: [i32; 3], climbed_counts: bool) -> Option<f64> {
    let floor = ground.top([x, y, z], climbed_counts).or_else(|| {
        let below = ground.top([x, y - 1, z], climbed_counts)?;
        (below >= 1.0).then_some(below - 1.0)
    })?;
    (floor < 1.0).then_some(floor)
}

fn fits(ground: &dyn Ground, at: [f64; 3], [width, height]: [f64; 2]) -> bool {
    ground.free(Aabb::of_entity(at.into(), width, height))
}

/// The middle of the block `pos` at `floor` above its foot.
fn middle([x, y, z]: [i32; 3], floor: f64) -> [f64; 3] {
    [f64::from(x) + 0.5, f64::from(y) + floor, f64::from(z) + 0.5]
}

fn beside_boat(ground: &dyn Ground, boat: Vehicle, rider: Leaver) -> Option<[f64; 3]> {
    let [x, y, z] = boat.position;
    let wide = boat.width * f64::from(std::f32::consts::SQRT_2);
    let [dx, dz] = escape(wide, rider.width, rider.yaw);
    let [tx, tz] = [x + dx, z + dz];
    let [bx, by, bz] = [block(tx), block(y + boat.height), block(tz)];
    // Nobody is put into water.
    if ground.water([bx, by - 1, bz]) {
        return None;
    }
    let floors: Vec<f64> = [by, by - 1]
        .into_iter()
        .filter_map(|y| floor(ground, [bx, y, bz], true).map(|f| f64::from(y) + f))
        .collect();
    rider.poses().find_map(|pose| {
        let spots = floors.iter().map(|&y| [tx, y, tz]);
        spots.into_iter().find(|&at| fits(ground, at, pose))
    })
}

fn beside_cart(
    ground: &dyn Ground,
    cart: Vehicle,
    rider: Leaver,
    forward: [i32; 2],
) -> Option<[f64; 3]> {
    let [x, y, z] = cart.position.map(block);
    rider.poses().find_map(|[width, height]| {
        // A swimmer is not put a block down.
        let rises: &[i32] = if height < 1.0 { &[0, 1] } else { &[0, 1, -1] };
        let reach = width.min(1.0);
        rises.iter().find_map(|&rise| {
            around(forward).into_iter().find_map(|[ox, oz]| {
                let pos = [x + ox, y + rise, z + oz];
                let at = middle(pos, floor(ground, pos, false)?);
                fits(ground, at, [reach, height]).then_some(at)
            })
        })
    })
}

fn beside_animal(ground: &dyn Ground, animal: Vehicle, rider: Leaver) -> Option<[f64; 3]> {
    let [x, y, z] = animal.position.map(block);
    rider.poses().find_map(|pose| {
        around(facing(animal.yaw)).into_iter().find_map(|[ox, oz]| {
            let pos = [x + ox, y, z + oz];
            let at = middle(pos, floor(ground, pos, true)?);
            fits(ground, at, pose).then_some(at)
        })
    })
}

fn beside_horse(ground: &dyn Ground, horse: Vehicle, rider: Leaver) -> Option<[f64; 3]> {
    let [x, y, z] = horse.position;
    let hand = if rider.left_handed { -90.0 } else { 90.0 };
    let limit = y + horse.height + 0.75;
    [hand, -hand].into_iter().find_map(|turn| {
        let [dx, dz] = escape(horse.width, rider.width, horse.yaw + turn);
        let [tx, tz] = [x + dx, z + dz];
        rider.poses().find_map(|pose| {
            let mut pos = [block(tx), block(y), block(tz)];
            while f64::from(pos[1]) < limit {
                if let Some(floor) = floor(ground, pos, true) {
                    let at = [tx, f64::from(pos[1]) + floor, tz];
                    if at[1] > limit {
                        break;
                    }
                    if fits(ground, at, pose) {
                        return Some(at);
                    }
                }
                pos[1] += 1;
            }
            None
        })
    })
}

fn beside_strider(ground: &dyn Ground, strider: Vehicle, rider: Leaver) -> Option<[f64; 3]> {
    let [x, y, z] = strider.position;
    let top = y + strider.height;
    let mut blocks: Vec<[i32; 3]> = Vec::new();
    for turn in [0.0, -22.5, 22.5, -45.0, 45.0] {
        let [dx, dz] = escape(strider.width, rider.width, rider.yaw + turn);
        let mut pos = [block(x + dx), block(top), block(z + dz)];
        let mut height = top;
        while height > y - 0.5 {
            if !blocks.contains(&pos) {
                blocks.push(pos);
            }
            pos[1] -= 1;
            height -= 1.0;
        }
    }
    blocks
        .into_iter()
        .filter(|&pos| !ground.lava(pos))
        .find_map(|pos| {
            let at = middle(pos, floor(ground, pos, true)?);
            rider
                .poses()
                .any(|pose| fits(ground, at, pose))
                .then_some(at)
        })
}
