//! What wind charged, weaving, oozing and infested do to the world around a player or a mob,
//! as vanilla's `onMobRemoved` and `onMobHurt`: the first three when its body goes, and
//! infested at a hit
//! ([ADR-2861](../../../../../docs/adr/ADR-2861-potion-death-effects.md)).
//!
//! `ponytail:` no particles show, as for a wind charge. Upgrade path: the particles of the
//! burst, the cobwebs and the slimes.

use orewyn_shared::world::behaviour::{BlockView as _, Effect as BlockEffect, Pos};
use orewyn_shared::world::game_rules::{MAX_ENTITY_CRAMMING, MOB_GRIEFING};
use orewyn_shared::world::physics::Aabb;
use orewyn_shared::world::ticks::TickRandom;

use super::shape::mob_size;
use crate::kernel::blocks::effects::Cue;
use crate::kernel::blocks::write::Editor;
use crate::kernel::entities::cubes::SIZE;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{Effect, Effects, MetadataValue, SoundCategory};

const SALT: u64 = 0x0062_7572_7374;
/// The height of a player who stands.
const PLAYER_HEIGHT: f64 = 1.8;
const PLAYER_WIDTH: f64 = 0.6;
/// The level event of cobwebs that appear.
const COBWEBS: i32 = 3018;
/// The places that weaving tries.
const TRIES: u32 = 15;
/// The size of an oozed slime, and how far around the body slimes count as crowding.
const SLIME_SIZE: i32 = 2;
const CROWD: f64 = 2.0;
/// The speed of a silverfish that leaves its host.
const LEAPS: f64 = 0.3;

/// The body that an effect acts from.
struct Host {
    world: String,
    feet: [f64; 3],
    width: f64,
    height: f64,
    /// `[yaw, pitch]`.
    look: [f32; 2],
    player: bool,
}

impl State {
    fn host(&self, id: EntityId) -> Option<Host> {
        if let Some(world) = self.members.get(&id) {
            let at = self.activity.positions.get(&id)?;
            return Some(Host {
                world: world.clone(),
                feet: at.block(),
                width: PLAYER_WIDTH,
                height: PLAYER_HEIGHT,
                look: [at.yaw, at.pitch],
                player: true,
            });
        }
        let e = self.entities.all.get(&id)?;
        let (width, height) = mob_size(e)?;
        Some(Host {
            world: e.world().clone(),
            feet: e.position,
            width,
            height,
            look: e.rotation,
            player: false,
        })
    }

    /// The body of a mob goes.
    pub(super) fn mob_effects_go(&mut self, id: EntityId) {
        if let Some(e) = self.entities.all.get(&id) {
            let effects = e.wounds.effects.clone();
            self.effects_go(id, &effects);
        }
    }

    /// The body of `id`, which died with `effects`, goes.
    pub(crate) fn effects_go(&mut self, id: EntityId, effects: &Effects) {
        let has = |effect| effects.get(effect).is_some();
        let (wind, weaving, oozing) = (
            has(Effect::WindCharged),
            has(Effect::Weaving),
            has(Effect::Oozing),
        );
        if !(wind || weaving || oozing) {
            return;
        }
        let Some(host) = self.host(id) else {
            return;
        };
        let mut random = TickRandom::new(&[SALT, self.tick, id.0]);
        if wind {
            self.burst_of_wind(&host, &mut random);
        }
        let griefs = self.rules_of(&host.world).bool(MOB_GRIEFING);
        if weaving && (host.player || griefs) {
            self.weave(&host, &mut random);
        }
        if oozing {
            self.ooze(id, &host, &mut random);
        }
    }

    fn burst_of_wind(&mut self, host: &Host, random: &mut TickRandom) {
        let [x, y, z] = host.feet;
        let center = [x, y + host.height / 2.0, z];
        #[expect(clippy::cast_precision_loss, reason = "a number under 1000")]
        let radius = 3.0 + random.next_below(1000) as f32 / 500.0;
        self.gust(
            &host.world,
            center,
            radius,
            1.0,
            None,
            "minecraft:wind_charged",
        );
        let sound = "entity.breeze.wind_burst";
        self.sound_near(&host.world, center, sound, SoundCategory::Block, (1.0, 1.0));
    }

    /// Two or three cobwebs on floors next to the body.
    fn weave(&mut self, host: &Host, random: &mut TickRandom) {
        #[expect(clippy::cast_possible_truncation, reason = "a block coordinate")]
        let [x, y, z] = host.feet.map(|v| v.floor() as i32);
        let wanted = 2 + random.next_below(2) as usize;
        let mut webs: Vec<Pos> = Vec::new();
        for _ in 0..TRIES {
            let mut near = |v: i32| v - 1 + i32::try_from(random.next_below(3)).unwrap_or(1);
            let at = [near(x), near(y), near(z)];
            if webs.len() < wanted && !webs.contains(&at) && self.takes_web(&host.world, at) {
                webs.push(at);
            }
        }
        for at in webs {
            self.place_web(&host.world, at);
        }
    }

    /// Whether `at` can be replaced and stands on a full floor.
    fn takes_web(&self, world: &str, [x, y, z]: Pos) -> bool {
        let Some(chunks) = self.chunks.get(world) else {
            return false;
        };
        let traits = chunks.state([x, y, z]).and_then(|s| chunks.traits(s));
        let below = chunks.state([x, y - 1, z]);
        let top = below
            .zip(chunks.providers.physics.as_ref())
            .and_then(|(s, p)| p.boxes(s).iter().map(|b| b.max.y).reduce(f64::max));
        traits.is_some_and(|t| t.replaceable) && top.is_some_and(|t| (t - 1.0).abs() < 1e-6)
    }

    fn place_web(&mut self, world: &str, at: Pos) {
        let changed = self.blocks.changed.entry(world.to_owned()).or_default();
        let Some(chunks) = self.chunks.get_mut(world) else {
            return;
        };
        let web = chunks
            .registry()
            .and_then(|r| r.state_id_or_default("minecraft:cobweb", &[]));
        if let Some(web) = web {
            let event = BlockEffect::Level {
                event: COBWEBS,
                data: 0,
            };
            changed.cues.push(Cue::new(at, event));
            Editor::new(chunks, changed).set(at, web, false);
        }
    }

    /// Two slimes, or as many as the cramming limit leaves room for.
    fn ooze(&mut self, id: EntityId, host: &Host, random: &mut TickRandom) {
        let [x, y, z] = host.feet;
        let cramming = self.rules_of(&host.world).int(MAX_ENTITY_CRAMMING);
        let room = if cramming < 1 {
            2
        } else {
            let around = Aabb::of_entity(
                [x, y - CROWD, z].into(),
                host.width + 2.0 * CROWD,
                host.height + 2.0 * CROWD,
            );
            let near = self.entities.all.near(&host.world, &around);
            let slimes = near.into_iter().filter(|o| {
                let e = self.entities.all.get(o);
                let kind = e.and_then(|e| e.kind.info());
                *o != id && kind.is_some_and(|k| k.name == "slime")
            });
            let crowd = slimes.count();
            i32::try_from(crowd).map_or(0, |crowd| (cramming - crowd).clamp(0, 2))
        };
        for _ in 0..room {
            let yaw = yaw_of(random);
            let Some(slime) = self.egg_mob(&host.world, "slime", [x, y + 0.5, z], yaw) else {
                return;
            };
            if let Some(slime) = self.entities.all.get_mut(&slime) {
                slime.describe(vec![(SIZE, MetadataValue::Int(SLIME_SIZE))]);
            }
        }
    }

    /// A hit that counted on `id`, which may let one or two silverfish out.
    pub(crate) fn infest(&mut self, id: EntityId, effects: &Effects, health: f32) {
        if effects.get(Effect::Infested).is_none() {
            return;
        }
        let seed = [SALT, self.tick, id.0, u64::from(health.to_bits())];
        let mut random = TickRandom::new(&seed);
        if random.next_below(10) != 0 {
            return;
        }
        let Some(host) = self.host(id) else {
            return;
        };
        let [x, y, z] = host.feet;
        let at = [x, y + host.height / 2.0, z];
        for _ in 0..=random.next_below(2) {
            let yaw = yaw_of(&mut random);
            let Some(fish) = self.egg_mob(&host.world, "silverfish", at, yaw) else {
                return;
            };
            let turn = f64::from(random.next_between(-1000, 1000)) / 1000.0;
            if let Some(fish) = self.entities.all.get_mut(&fish) {
                fish.velocity = leap(host.look, turn * std::f64::consts::FRAC_PI_2);
                fish.pushed = true;
            }
            let sound = "entity.silverfish.hurt";
            self.sound_near(&host.world, at, sound, SoundCategory::Hostile, (1.0, 1.0));
        }
    }
}

fn yaw_of(random: &mut TickRandom) -> f32 {
    f32::from(u16::try_from(random.next_below(360)).unwrap_or_default())
}

/// The way the host looks, turned by `turn` around the vertical.
fn leap([yaw, pitch]: [f32; 2], turn: f64) -> [f64; 3] {
    let (yaw, pitch) = (f64::from(yaw).to_radians(), f64::from(pitch).to_radians());
    let x = -libm::sin(yaw) * libm::cos(pitch) * LEAPS;
    let y = -libm::sin(pitch) * LEAPS * 1.5;
    let z = libm::cos(yaw) * libm::cos(pitch) * LEAPS;
    let (sin, cos) = (libm::sin(turn), libm::cos(turn));
    [x * cos + z * sin, y, z * cos - x * sin]
}
