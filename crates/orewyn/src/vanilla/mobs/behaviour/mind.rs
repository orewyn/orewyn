//! One animal from tick to tick: its goals, the path that it walks and where its head points.

use orewyn_shared::ai::block_of;
use orewyn_shared::ai::goals::is_full_tick;
use orewyn_shared::world::mobs::{
    MobAction, MobAttack, MobLooks, MobMind, MobSenses, MobTarget, MobWorld,
};
use orewyn_shared::world::physics::Drive;

use super::anger::Jaws;
use super::breach::Breach;
use super::curl::Curling;
use super::goal_set::Goals;
use super::head::Head;
use super::hop::Hop;
use super::lay::Lay;
use super::leash;
use super::swell::Charge;
use super::way::Path;
use super::{Body, SEEN};

mod spawn;

/// The mind of one animal.
pub struct Mind {
    grazes: bool,
    pub(super) speed: f32,
    pub(super) flight: Option<f32>,
    goals: Goals,
    pub(super) body: Body,
    pub(super) path: Option<Path>,
    /// The wait for the next egg of one that lays.
    pub(super) lay: Option<Lay>,
    /// The shell of one that rolls up.
    pub(super) curling: Option<Curling>,
    /// The hops of one that hops.
    hop: Option<Hop>,
    /// The fuse of one that explodes.
    pub(super) charge: Option<Charge>,
    head: Head,
    jaws: Jaws,
    breach: Breach,
    /// How far its paths reach: the `follow_range` attribute.
    pub(super) follow_range: f32,
    /// How much faster a baby of it is.
    baby_speed: f32,
    age: u32,
    /// Spreads the mobs over the two kinds of ticks.
    spread: u32,
}

impl std::fmt::Debug for Mind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Mind")
            .field("body", &self.body)
            .finish_non_exhaustive()
    }
}

impl Mind {
    fn choose(&mut self, senses: &MobSenses<'_>, world: &dyn MobWorld) {
        self.body.feet = senses.feet;
        self.body.grazeable = self.grazes && world.grazeable(block_of(senses.feet));
        self.body.graze = None;
        self.body.eye_y = senses.feet[1] + f64::from(senses.size[2]);
        self.body.walking = self.path.is_some();
        self.body.see(senses.feet, senses.players);
        (self.body.baby, self.body.in_love) = (senses.baby, senses.in_love);
        // One that rolls up runs from its surroundings only, not from who hits it.
        self.body.hurt = senses.hurt && !(self.curling.is_some() && senses.attacked);
        (self.body.sitting, self.body.owner) = (senses.sitting, senses.owner);
        (self.body.target, self.body.sees_target) = (senses.target, senses.sees_target);
        self.body.ignited = senses.ignited;
        self.body.feared.clear();
        self.body.feared.extend_from_slice(senses.feared);
        self.body.breaks_doors = senses.breaks_doors;
        self.body.mate = None;
        self.body.peers.clear();
        let feet = senses.feet;
        let near = |at: [f64; 3]| {
            let far: f64 = (0..3).map(|i| (at[i] - feet[i]).powi(2)).sum();
            far <= SEEN * SEEN
        };
        if senses.baby || senses.in_love {
            let others = senses.peers.iter().filter(|p| p.id != senses.id);
            self.body.peers.extend(others.filter(|p| near(p.feet)));
        }
        self.remember(senses);
        self.age = self.age.saturating_add(1);
        if is_full_tick(self.age, self.spread) {
            self.goals.tick(&mut self.body);
        } else {
            self.goals.tick_running(&mut self.body, false);
        }
    }

    /// Takes in what a mob that lives in a hive senses.
    fn remember(&mut self, senses: &MobSenses<'_>) {
        let Some(forage) = senses.forage else {
            return;
        };
        let hive = &mut self.body.hive;
        (hive.nectar, hive.homeward) = (forage.nectar, forage.homeward);
        hive.without_nectar = if forage.nectar {
            0
        } else {
            hive.without_nectar.saturating_add(1)
        };
        (hive.enter, hive.gathered) = (None, false);
        if let Some(found) = forage.found {
            (hive.flower, hive.home) = (found.flower, found.hive);
        }
    }
}

impl MobMind for Mind {
    fn tick(&mut self, senses: MobSenses<'_>, world: &mut dyn MobWorld) -> MobAction {
        let curl = self.curl(&senses, world);
        if self.curling.as_ref().is_some_and(Curling::curled) {
            return self.lie(&senses, curl);
        }
        self.choose(&senses, world);
        if let Some(holder) = senses.leash {
            self.body.wanted = Some(leash::wanted(senses.feet, holder));
        }
        let teleport = self.jump(world);
        self.plan(&senses, world);
        let step = self.walk(&senses);
        let walks = step.is_some();
        let (yaw, mut drive) = step.unwrap_or_else(|| (senses.yaw, Drive::default()));
        drive.floats = true;
        let hop = self.hop.as_mut().and_then(|hop| {
            let pace = self.path.as_ref().map_or(0.0, |p| p.speed);
            hop.step(senses.on_ground, walks, pace, &mut drive)
        });
        if self.flight.is_some() {
            let climb = self
                .path
                .as_ref()
                .map_or(0.0, |p| p.walk.climb(senses.feet));
            drive = drive.flying(climb);
        }
        drive.jump |= world.water(block_of(senses.feet));
        let (look, eye_y) = (self.body.look, self.body.eye_y);
        let (yaw, head) = self.head.turn(&senses, look, eye_y, yaw, walks);
        let mate = self.body.mate.take();
        let lays = self.shed(&senses);
        // One that explodes does not bite.
        let bites = self.charge.is_none() && self.jaws.tick(&self.body, senses.size);
        let fuse = self.swell(&senses);
        if senses.baby {
            drive.speed *= self.baby_speed;
        }
        let door = self.breach.tick(&senses, world, yaw, walks);
        MobAction {
            door,
            target: MobTarget::Keep,
            attack: bites.then_some(MobAttack::Bite),
            yaw,
            head,
            drive,
            mate,
            baby: None,
            lays,
            hop,
            teleport,
            enter: self.body.hive.enter.take(),
            gathered: std::mem::take(&mut self.body.hive.gathered),
            graze: self.body.graze.take(),
            jet: None,
            curl,
            fuse,
            looks: MobLooks::default(),
            take: None,
            throw_item: None,
            answer: None,
            throws: false,
            tames: false,
            attributes: None,
        }
    }
}
