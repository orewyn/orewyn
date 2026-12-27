//! Rolling up, as `ArmadilloScareDetected` and `ArmadilloBallUp` of 26.4.1: danger is
//! remembered for a while, and the mob rolls up, hides and unrolls as that memory fades.

use orewyn_shared::ai::block_of;
use orewyn_shared::world::mobs::{Curl, MobAction, MobLooks, MobSenses, MobTarget, MobWorld};
use orewyn_shared::world::physics::Drive;
use orewyn_shared::world::ticks::TickRandom;

use super::Mind;

/// The ticks for which danger is remembered.
const MEMORY: u32 = 80;
/// The ticks of rolling up, and of unrolling.
const ROLLING: u32 = 10;
const UNROLLING: u32 = 30;
/// The shortest ticks from one peek to the next but one, and how much longer they may be.
const PEEK: u32 = 150;
const PEEK_SPREAD: u32 = 301;
/// How far off a player or an undead mob scares, to each side and up and down, from box to
/// box.
const REACH: f64 = 7.0;
const HEIGHT: f64 = 2.0;
/// The width and height of what scares, taken as those of a player.
const THEIRS: [f64; 2] = [0.6, 1.8];

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Shell {
    #[default]
    Open,
    Rolling(u32),
    Hidden,
    Unrolling,
}

/// The shell of a mob that rolls up, from tick to tick.
#[derive(Debug, Default)]
pub(super) struct Curling {
    shell: Shell,
    /// The ticks for which it still remembers danger.
    danger: u32,
    /// The ticks to the next peek.
    peek: u32,
    /// It saw danger in the last tick.
    threatened: bool,
}

/// Whether what has its feet at `them` is near enough to scare the mob of `senses`.
///
/// `ponytail:` what scares is taken to be as big as a player. Upgrade path: its own box.
fn near(senses: &MobSenses<'_>, them: [f64; 3]) -> bool {
    let [width, height, _] = senses.size.map(f64::from);
    let side = REACH + f64::midpoint(width, THEIRS[0]);
    let rise = them[1] - senses.feet[1];
    (them[0] - senses.feet[0]).abs() < side
        && (them[2] - senses.feet[2]).abs() < side
        && rise < height + HEIGHT
        && rise > -(THEIRS[1] + HEIGHT)
}

impl Curling {
    /// Whether it is curled, and so neither walks nor looks about.
    pub(super) fn curled(&self) -> bool {
        self.shell != Shell::Open
    }

    fn feels_danger(senses: &MobSenses<'_>) -> bool {
        senses.attacked
            || (senses.players.iter()).any(|p| p.frightening && near(senses, p.feet))
            || senses.undead.iter().any(|&at| near(senses, at))
    }

    /// One tick. `calm` is false for one that cannot stay rolled up: in water, on a lead or
    /// running from its surroundings.
    pub(super) fn tick(
        &mut self,
        senses: &MobSenses<'_>,
        calm: bool,
        random: &mut TickRandom,
    ) -> Option<Curl> {
        let threatened = calm && Self::feels_danger(senses);
        self.danger = match (calm, threatened) {
            (false, _) => 0,
            (true, true) => MEMORY,
            (true, false) => self.danger.saturating_sub(1),
        };
        if self.danger == 0 {
            // Also one that was loaded rolled up.
            let was = std::mem::take(&mut self.shell);
            return (was != Shell::Open || senses.curled).then_some(Curl::Stands);
        }
        if threatened != self.threatened {
            self.threatened = threatened;
            self.peek = PEEK + random.next_below(PEEK_SPREAD);
        }
        let (shell, step) = match self.shell {
            Shell::Open if senses.on_ground => (Shell::Rolling(0), Some(Curl::Rolls)),
            Shell::Rolling(ticks) if ticks >= ROLLING => (Shell::Hidden, Some(Curl::Hides)),
            Shell::Rolling(ticks) => (Shell::Rolling(ticks + 1), None),
            Shell::Hidden if self.danger < UNROLLING => (Shell::Unrolling, Some(Curl::Unrolls)),
            Shell::Hidden => (Shell::Hidden, self.peeks(senses, random)),
            Shell::Unrolling if self.danger > UNROLLING => (Shell::Hidden, Some(Curl::Hides)),
            same => (same, None),
        };
        self.shell = shell;
        step
    }

    fn peeks(&mut self, senses: &MobSenses<'_>, random: &mut TickRandom) -> Option<Curl> {
        self.peek = self.peek.saturating_sub(1);
        if self.peek > 0 || !self.threatened || !senses.on_ground {
            return None;
        }
        self.peek = PEEK + random.next_below(PEEK_SPREAD);
        Some(Curl::Peeks)
    }
}

impl Mind {
    /// Moves the shell of one that rolls up.
    pub(super) fn curl(&mut self, senses: &MobSenses<'_>, world: &dyn MobWorld) -> Option<Curl> {
        let panics = senses.hurt && !senses.attacked;
        let calm = !panics && senses.leash.is_none() && !world.water(block_of(senses.feet));
        self.curling
            .as_mut()?
            .tick(senses, calm, &mut self.body.random)
    }

    /// What a mob does that is curled up: nothing, but what grows in it still does.
    pub(super) fn lie(&mut self, senses: &MobSenses<'_>, curl: Option<Curl>) -> MobAction {
        (self.path, self.body.wanted) = (None, None);
        MobAction {
            yaw: senses.yaw,
            head: [senses.yaw, 0.0],
            drive: Drive {
                floats: true,
                ..Drive::default()
            },
            mate: None,
            baby: None,
            lays: self.shed(senses),
            hop: None,
            teleport: None,
            enter: None,
            gathered: false,
            graze: None,
            door: None,
            target: MobTarget::Keep,
            attack: None,
            jet: None,
            curl,
            fuse: None,
            looks: MobLooks::default(),
            take: None,
            throw_item: None,
            answer: None,
            throws: false,
            tames: false,
            attributes: None,
        }
    }

    /// Whether a grown one lays an egg or sheds now.
    pub(super) fn shed(&mut self, senses: &MobSenses<'_>) -> bool {
        let grown = self.lay.as_mut().filter(|_| !senses.baby);
        grown.is_some_and(|lay| lay.tick(&mut self.body.random))
    }
}
