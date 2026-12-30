//! What the goals of one mob see and ask for.

use super::block_of;
use orewyn_shared::world::mobs::{Graze, MobHive, MobPeer, MobPlayer};
use orewyn_shared::world::ticks::TickRandom;

use super::Wanted;

/// How far any goal sees players and peers.
const SEEN: f64 = 16.0;

/// Whether a mob whose feet are at `feet` sees who has their feet at `at`.
pub(super) fn seen(feet: [f64; 3], at: [f64; 3]) -> bool {
    let far: f64 = (0..3).map(|i| (at[i] - feet[i]).powi(2)).sum();
    far <= SEEN * SEEN
}

/// A random block at most `side` blocks to each side of the given one and `height` up or down.
pub(super) fn block_near(
    random: &mut TickRandom,
    [x, y, z]: [i32; 3],
    [side, height]: [i32; 2],
) -> [i32; 3] {
    let mut near = |r: i32| random.next_between(-r, r);
    [x + near(side), y + near(height), z + near(side)]
}

/// What the goals of one mob see and ask for.
#[derive(Debug)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent facts, not a state"
)]
pub(super) struct Body {
    pub(super) feet: [f64; 3],
    pub(super) eye_y: f64,
    /// The players near it in this tick.
    pub(super) players: Vec<MobPlayer>,
    pub(super) random: TickRandom,
    /// Whether it still walks a path.
    pub(super) walking: bool,
    pub(super) wanted: Option<Wanted>,
    /// What it looks at.
    pub(super) look: Option<[f64; 3]>,
    pub(super) baby: bool,
    pub(super) in_love: bool,
    /// It was hurt a moment ago.
    pub(super) hurt: bool,
    /// The others of its kind near it, when it is in love or a baby.
    pub(super) peers: Vec<MobPeer>,
    /// The peer that it has a baby with in this tick.
    pub(super) mate: Option<u128>,
    /// It was told to sit.
    pub(super) sitting: bool,
    /// The feet of its owner, when it can follow them.
    pub(super) owner: Option<[f64; 3]>,
    /// The feet of whom it is angry at.
    pub(super) target: Option<[f64; 3]>,
    /// It sees its target.
    pub(super) sees_target: bool,
    /// Something lit its fuse for good.
    pub(super) ignited: bool,
    /// Its fuse runs.
    pub(super) swelling: bool,
    /// The feet of the mobs that it runs from.
    pub(super) feared: Vec<[f64; 3]>,
    /// It runs after its target and bites what it reaches.
    pub(super) attacking: bool,
    /// There is grass to eat where it stands.
    pub(super) grazeable: bool,
    /// It breaks wooden doors now.
    pub(super) breaks_doors: bool,
    /// The step of eating that it takes in this tick.
    pub(super) graze: Option<Graze>,
    /// What it knows of flowers and hives, when it lives in one.
    pub(super) hive: HiveLife,
}

/// What a mob that lives in a hive remembers between its looks around.
#[derive(Debug, Default)]
pub(super) struct HiveLife {
    pub(super) nectar: bool,
    /// It is night or it rains.
    pub(super) homeward: bool,
    pub(super) flower: Option<[i32; 3]>,
    pub(super) home: Option<MobHive>,
    /// The ticks since it last had nectar.
    pub(super) without_nectar: u32,
    /// The hive that it goes into in this tick.
    pub(super) enter: Option<[i32; 3]>,
    /// It gathered nectar in this tick.
    pub(super) gathered: bool,
}

impl Body {
    /// A mob that has seen and wants nothing yet.
    pub(super) fn new(random: TickRandom) -> Self {
        Self {
            feet: [0.0; 3],
            eye_y: 0.0,
            players: Vec::new(),
            random,
            walking: false,
            wanted: None,
            look: None,
            baby: false,
            in_love: false,
            hurt: false,
            peers: Vec::new(),
            mate: None,
            sitting: false,
            owner: None,
            target: None,
            sees_target: false,
            ignited: false,
            swelling: false,
            feared: Vec::new(),
            attacking: false,
            hive: HiveLife::default(),
            grazeable: false,
            breaks_doors: false,
            graze: None,
        }
    }

    /// Takes where its feet are and the players near them.
    pub(super) fn see(&mut self, feet: [f64; 3], players: &[MobPlayer]) {
        self.feet = feet;
        self.players.clear();
        let near = players.iter().filter(|p| seen(feet, p.feet.into()));
        self.players.extend(near.cloned());
    }

    /// Asks to walk at `speed` to one of a few random blocks at most `side` blocks away and
    /// `height` up or down.
    pub(super) fn walk_near(&mut self, radius: [i32; 2], speed: f32) {
        const TRIES: usize = 10;
        let at = block_of(self.feet);
        let targets = (0..TRIES)
            .map(|_| block_near(&mut self.random, at, radius))
            .collect();
        self.wanted = Some(Wanted::Stroll(targets, speed));
        self.walking = true;
    }

    /// The square of the distance from its feet to `to`.
    pub(super) fn distance_sq(&self, to: [f64; 3]) -> f64 {
        let from = self.feet;
        (0..3).map(|i| (to[i] - from[i]) * (to[i] - from[i])).sum()
    }

    /// The nearest player within `range` blocks that `wanted` accepts.
    pub(super) fn nearest(
        &self,
        range: f64,
        wanted: impl Fn(&MobPlayer) -> bool,
    ) -> Option<&MobPlayer> {
        self.players
            .iter()
            .filter(|p| self.distance_sq(p.feet.into()) <= range * range && wanted(p))
            .min_by(|a, b| {
                self.distance_sq(a.feet.into())
                    .total_cmp(&self.distance_sq(b.feet.into()))
            })
    }

    /// The nearest peer that `wanted` accepts.
    pub(super) fn nearest_peer(&self, wanted: impl Fn(&MobPeer) -> bool) -> Option<&MobPeer> {
        self.peers.iter().filter(|p| wanted(p)).min_by(|a, b| {
            self.distance_sq(a.feet.into())
                .total_cmp(&self.distance_sq(b.feet.into()))
        })
    }

    pub(super) fn peer(&self, id: u128) -> Option<&MobPeer> {
        self.peers.iter().find(|p| p.id == id)
    }

    pub(super) fn player(&self, id: u128) -> Option<&MobPlayer> {
        self.players.iter().find(|p| p.id == id)
    }

    /// Whether an event of the chance of 1 in `one_in` happens.
    pub(super) fn chance(&mut self, one_in: u32) -> bool {
        self.random.next_below(one_in) == 0
    }
}
