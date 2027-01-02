//! The little that a mob of `test:stock` does: one step of each kind that the core carries
//! out, on a trigger that a test can set. It goes in a straight line to whom it is angry at,
//! its leash, its owner, its mate or the food of a player, and nowhere otherwise.

use orewyn::chunks::BlockPos;
use orewyn::chunks::mobs::{
    Curl, DoorStrike, Fuse, Graze, Jet, MobAction, MobAttack, MobAttributes, MobMind, MobSenses,
    MobTarget, MobWorld,
};
use orewyn::chunks::physics::Drive;

/// A sheep lowers its head every so many ticks over grass, and bites this long after.
const GRAZES_EVERY: u32 = 100;
const BITES_AFTER: u32 = 36;
/// The ticks from the hiss of a creeper to its explosion. It is lit, or a player holds gunpowder.
const FUSE: u32 = 30;
/// The ticks that a zombie hits a door until it breaks.
const DOOR: u32 = 240;
/// The ticks from one stroke of a squid to the next.
const STROKE: u32 = 40;
/// The ticks that a hit armadillo stays rolled up.
const ROLLED: u32 = 200;

#[derive(Debug)]
pub(crate) enum Habit {
    Idle,
    Grazes(u32),
    Fuse(u32),
    Breaches(u32),
    Curls(u32),
    Strokes(u32),
}

#[derive(Debug)]
pub(crate) struct Mind {
    pub habit: Habit,
    /// The item that it follows a player with.
    pub food: Option<&'static str>,
    /// It goes for whoever hurts it, and bites them.
    pub bites: bool,
    /// It stays in the air while it goes nowhere.
    pub hovers: bool,
}

#[allow(
    clippy::cast_possible_truncation,
    reason = "a test plugin near the origin"
)]
fn floor(v: f64) -> i32 {
    let whole = v as i32;
    if f64::from(whole) > v {
        whole - 1
    } else {
        whole
    }
}

fn strokes(t: &mut u32, at: [i32; 3], world: &dyn MobWorld, action: &mut MobAction) {
    if world.water(BlockPos::from(at)) {
        *t = (*t + 1) % STROKE;
        action.jet = Some(match *t {
            0 => Jet::Starts,
            1..10 => Jet::Push([0.1, 0.0, 0.0].into()),
            _ => Jet::Glide,
        });
    }
}

fn grazes(t: &mut u32, at: [i32; 3], world: &dyn MobWorld, action: &mut MobAction) {
    if *t == 0 && !world.grazeable(BlockPos::from(at)) {
        return;
    }
    *t += 1;
    if *t == GRAZES_EVERY - BITES_AFTER {
        action.graze = Some(Graze::Starts);
    }
    if *t >= GRAZES_EVERY {
        action.graze = Some(Graze::Bites);
        *t = 0;
    }
}

fn swells(t: &mut u32, senses: &MobSenses<'_>, action: &mut MobAction) {
    let gunpowder = Some("minecraft:gunpowder");
    let baited = (senses.players.iter()).any(|p| p.held[0].as_deref() == gunpowder);
    if !senses.ignited && !baited {
        return;
    }
    *t += 1;
    if *t == 1 {
        action.fuse = Some(Fuse::Swells);
    }
    if *t == FUSE {
        action.fuse = Some(Fuse::Explodes);
    }
}

fn breaches(t: &mut u32, at: [i32; 3], may: bool, world: &dyn MobWorld, action: &mut MobAction) {
    let mut beside = [[0, 0, -1], [0, 0, 1], [-1, 0, 0], [1, 0, 0]]
        .iter()
        .map(|[dx, dy, dz]| BlockPos::from([at[0] + dx, at[1] + dy, at[2] + dz]));
    let door = beside.find(|&b| world.wooden_door(b));
    if let Some(door) = door.filter(|_| may) {
        *t += 1;
        action.door = Some(DoorStrike {
            at: door,
            ticks: *t,
        });
        if *t >= DOOR {
            *t = 0;
        }
    }
}

fn curls(t: &mut u32, attacked: bool, action: &mut MobAction) {
    if attacked && *t == 0 {
        *t = 1;
        action.curl = Some(Curl::Rolls);
    } else if *t > 0 {
        *t += 1;
        if *t == 10 {
            action.curl = Some(Curl::Hides);
        }
        if *t >= ROLLED {
            *t = 0;
            action.curl = Some(Curl::Stands);
        }
    }
}

impl MobMind for Mind {
    fn tick(&mut self, senses: MobSenses<'_>, world: &mut dyn MobWorld) -> MobAction {
        let mut action = MobAction::facing(senses.yaw);
        let [x, y, z] = senses.feet.into();
        let at = [floor(x), floor(y), floor(z)];
        match &mut self.habit {
            Habit::Idle => {}
            Habit::Strokes(t) => strokes(t, at, world, &mut action),
            Habit::Grazes(t) => grazes(t, at, world, &mut action),
            Habit::Fuse(t) => swells(t, &senses, &mut action),
            Habit::Breaches(t) => breaches(t, at, senses.breaks_doors, world, &mut action),
            Habit::Curls(t) => curls(t, senses.attacked, &mut action),
        }
        if self.hovers {
            action.drive = Drive::HOVER;
        }
        // A cow has a speed of its own, which a plugin can change.
        if self.food.is_some() && senses.attributes.is_none() {
            action.attributes = Some(MobAttributes {
                speed: 0.25,
                jump: 0.42,
                health: 10.0,
                strength: 0,
            });
        }
        self.go(&senses, &mut action);
        action
    }
}

/// How far an owner may get before their mob jumps to them.
const LEFT_BEHIND: f64 = 12.0;

impl Mind {
    /// Sets whom it mates with or bites, and walks there.
    fn go(&self, senses: &MobSenses<'_>, action: &mut MobAction) {
        let [x, _, z] = senses.feet.into();
        let far = |to: [f64; 3]| libm::hypot(to[0] - x, to[2] - z);
        let mate = (senses.peers.iter())
            .find(|p| senses.in_love && p.in_love && p.id != senses.id)
            .map(|p| {
                action.mate = Some(p.id);
                (<[f64; 3]>::from(p.feet), 1.5)
            });
        if let Some(by) = senses.hurt_by.filter(|_| self.bites && !senses.tamed) {
            action.target = MobTarget::Entity(by);
        }
        let target = senses.target.map(|at| {
            let at = <[f64; 3]>::from(at);
            if far(at) < 2.0 {
                action.attack = Some(MobAttack::Bite);
            }
            (at, 1.0)
        });
        // One that burns stays, so that a test sees where it dies.
        let follows = !senses.sitting && !senses.hurt;
        let owner = (senses.owner.filter(|_| follows)).map(<[f64; 3]>::from);
        if let Some(at) = owner.filter(|&at| far(at) > LEFT_BEHIND) {
            action.teleport = Some([at[0] - 2.0, at[1], at[2]].into());
            return;
        }
        let tempts = senses.players.iter().find(|p| {
            self.food.is_some() && p.held[0].as_deref() == self.food && far(p.feet.into()) < 10.0
        });
        let to = target
            .or(mate)
            .or_else(|| senses.leash.map(|at| (at.into(), 2.0)))
            .or_else(|| owner.map(|at| (at, 3.0)))
            .or_else(|| tempts.map(|p| (p.feet.into(), 2.5)));
        let Some((at, _)) = to.filter(|&(at, near)| far(at) > near) else {
            return;
        };
        #[allow(clippy::cast_possible_truncation, reason = "an angle")]
        let yaw = libm::atan2(at[2] - z, at[0] - x).to_degrees() as f32 - 90.0;
        action.yaw = yaw;
        action.head.yaw = yaw;
        action.drive = Drive {
            ahead: 0.25,
            speed: 0.25,
            floats: true,
            ..Drive::default()
        };
    }
}
