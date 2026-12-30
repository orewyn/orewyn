//! What a splash or lingering potion does where it bursts, as vanilla's
//! `AbstractThrownPotion` and its two kinds
//! ([ADR-0399](../../../../docs/adr/ADR-0399-thrown-potions-burst-in-the-kernel.md)).

use orewyn_shared::world::Vec3;
use orewyn_shared::world::behaviour::{BlockView, Effect as Cued, Pos};
use orewyn_shared::world::physics::Aabb;

use super::{Shot, Struck, Thrown};
use crate::kernel::blocks::effects::Cue;
use crate::kernel::blocks::write::Editor;
use crate::kernel::combat::{Potion, splash_duration, splash_scale};
use crate::kernel::melee::Projectile;
use crate::kernel::region::Position;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::item::{ItemStack, PotionContents};

/// The level events of a burst and of one with an instant effect, and their sounds.
const SPLASH: i32 = 2002;
const INSTANT_SPLASH: i32 = 2007;
const SPLASH_SOUND: i32 = 1053;
const INSTANT_SPLASH_SOUND: i32 = 1054;
/// The sound of a campfire that is put out.
const CAMPFIRE_OUT: i32 = 1009;
/// How far around a potion reaches, to the sides and up or down.
const RANGE: [f64; 3] = [4.0, 2.0, 4.0];
const RANGE_SQUARED: f64 = 16.0;
/// What a lingering potion multiplies durations by, unless the item says otherwise.
const LINGERING_SCALE: f32 = 0.25;
/// The entity types that water hurts: a property of the type in vanilla, not a tag.
const WATER_SENSITIVE: [&str; 4] = ["blaze", "enderman", "snow_golem", "strider"];

impl State {
    /// What the potion that `stack` holds does.
    pub(crate) fn potion_of(&self, stack: &ItemStack) -> Potion {
        let format = self.inventories.data.format.as_ref();
        let contents: PotionContents = format
            .filter(|_| !stack.components.is_empty())
            .map(|f| f.potion(&stack.components))
            .unwrap_or_default();
        let scale = if stack.kind.name == "minecraft:lingering_potion" {
            LINGERING_SCALE
        } else {
            1.0
        };
        Potion::of(contents, scale)
    }

    /// The effects that the suspicious stew `stack` gives who eats it, as a potion of them.
    pub(crate) fn stew_of(&self, stack: &ItemStack) -> Potion {
        let format = self.inventories.data.format.as_ref();
        let custom_effects = format
            .filter(|_| !stack.components.is_empty())
            .map(|f| f.stew_effects(&stack.components))
            .unwrap_or_default();
        let contents = PotionContents {
            custom_effects,
            ..PotionContents::default()
        };
        Potion::of(contents, 1.0)
    }

    /// The potion of `shot` bursts where it is, having hit `target` or a block.
    pub(super) fn burst(&mut self, world: &str, shot: &Shot, target: Option<EntityId>) {
        let Some(potion) = shot.potion.as_deref() else {
            return;
        };
        let at = shot.flight.position;
        if potion.is_water() {
            self.splash_water(world, shot);
        }
        if !potion.effects.is_empty() {
            if shot.kind == Thrown::LingeringPotion {
                let under = target.and_then(|t| self.feet_of(t)).unwrap_or(at);
                self.leave_cloud(world, under, shot.owner, shot.thrower, potion);
            } else {
                self.splash(world, shot, potion);
            }
        }
        #[expect(clippy::cast_possible_truncation, reason = "a block coordinate")]
        let pos: Pos = at.map(|v| v.floor() as i32);
        let (event, sound) = if potion.instant {
            (INSTANT_SPLASH, INSTANT_SPLASH_SOUND)
        } else {
            (SPLASH, SPLASH_SOUND)
        };
        let data = potion.color.cast_signed();
        let cues = vec![
            Cue::new(pos, Cued::Level { event, data }),
            Cue::new(
                pos,
                Cued::Level {
                    event: sound,
                    data: 0,
                },
            ),
        ];
        self.play(world, cues);
    }

    pub(crate) fn feet_of(&self, target: EntityId) -> Option<[f64; 3]> {
        let player = self.activity.positions.get(&target).map(Position::block);
        player
            .or_else(|| self.entities.all.get(&target).map(|e| e.position))
            .or_else(|| self.chunked(target).map(|c| c.position))
    }

    /// The players and mobs whose box is within reach of the potion, with it.
    fn around(&mut self, world: &str, body: &Aabb) -> Vec<(EntityId, Aabb)> {
        let range = Vec3::from(RANGE);
        let reach = Aabb {
            min: body.min - range,
            max: body.max + range,
        };
        let players = self.players.values();
        let mut all: Vec<_> = players
            .filter_map(|&p| Some((p, self.player_box(world, p)?)))
            .filter(|(_, body)| reach.intersects(body))
            .collect();
        all.extend(self.mobs_around(world, &reach));
        all
    }

    /// Gives every player and mob near the burst its effects, the more the nearer.
    fn splash(&mut self, world: &str, shot: &Shot, potion: &Potion) {
        let body = shot.flight.body();
        let margin = f64::from(shot.flight.margin());
        for (player, target) in self.around(world, &body) {
            let Some(scale) = splash_scale(&body, &target, margin) else {
                continue;
            };
            for effect in &potion.effects {
                if self.deaths.is_dead(player) {
                    break;
                }
                if effect.effect.is_instant() {
                    let from = shot.flight.position;
                    self.instant(player, shot.owner, from, effect, scale);
                } else if let Some(duration) =
                    splash_duration(effect.duration, scale, potion.duration_scale)
                {
                    let mut given = effect.clone();
                    given.duration = duration;
                    self.affect(player, given);
                }
            }
        }
    }

    /// A water bottle hurts the mobs near it that water hurts, and puts out the players and
    /// mobs near it.
    fn splash_water(&mut self, world: &str, shot: &Shot) {
        let from = shot.flight.position;
        for (player, _) in self.around(world, &shot.flight.body()) {
            let near = self.feet_of(player).is_some_and(|at| {
                let apart: f64 = at.iter().zip(from).map(|(a, b)| (a - b).powi(2)).sum();
                apart < RANGE_SQUARED
            });
            if !near {
                continue;
            }
            self.scald(player, shot);
            if let Some(e) = self.entities.all.get_mut(&player) {
                let fire = &mut e.wounds.exposure.fire;
                *fire = (*fire).min(0);
            } else {
                let fire = &mut self.exposure(player).fire;
                *fire = (*fire).min(0);
            }
        }
    }

    /// One damage from the water of `shot`, for a mob that water hurts.
    fn scald(&mut self, target: EntityId, shot: &Shot) {
        let kind = self.entities.all.get(&target).and_then(|e| e.kind.info());
        if !kind.is_some_and(|k| WATER_SENSITIVE.contains(&k.name)) {
            return;
        }
        let hurt = Projectile {
            attacker: shot.owner,
            direct: Some(shot.kind.entity()),
            velocity: [0.0; 3],
            kind: "indirect_magic",
            amount: 1.0,
            knocks_back: false,
            shove: None,
        };
        self.projectile_hit(target, &hurt);
    }

    /// A water bottle that hits a block puts out the fire, candles and campfires at the face
    /// it hit, beside it and behind it.
    pub(super) fn douse_fires(&mut self, world: &str, struck: Struck, velocity: [f64; 3]) {
        let face = struck.before(velocity);
        let [x, y, z] = face;
        let mut positions = vec![face, struck.block];
        positions.extend([[x - 1, y, z], [x + 1, y, z], [x, y, z - 1], [x, y, z + 1]]);
        for pos in positions {
            self.douse_at(world, pos);
        }
    }

    fn douse_at(&mut self, world: &str, pos: Pos) {
        let Some(chunks) = self.chunks.get_mut(world) else {
            return;
        };
        let found = chunks.state(pos).and_then(|state| {
            let registry = chunks.registry()?;
            let name = registry.block_name(state)?.to_owned();
            let lit = registry.state(state)?;
            if matches!(&*name, "minecraft:fire" | "minecraft:soul_fire") {
                return Some((chunks.air(), None));
            }
            let burns = name.ends_with("campfire") || name.ends_with("candle");
            let burns = burns || name.ends_with("candle_cake");
            let is_lit = lit
                .properties
                .iter()
                .any(|p| &*p.0 == "lit" && &*p.1 == "true");
            if !(burns && is_lit) {
                return None;
            }
            let properties: Vec<(&str, &str)> = lit
                .properties
                .iter()
                .map(|(k, v)| (&**k, if &**k == "lit" { "false" } else { &**v }))
                .collect();
            let next = registry.state_id(&name, &properties)?;
            Some((next, name.ends_with("campfire").then_some(CAMPFIRE_OUT)))
        });
        let Some((next, event)) = found else {
            return;
        };
        let changed = self.blocks.changed.entry(world.to_owned()).or_default();
        if let Some(event) = event {
            changed
                .cues
                .push(Cue::new(pos, Cued::Level { event, data: 0 }));
        }
        Editor::new(chunks, changed).set(pos, next, true);
    }
}
