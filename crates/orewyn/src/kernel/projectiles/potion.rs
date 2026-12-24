//! What a splash or lingering potion does where it bursts, as vanilla's
//! `AbstractThrownPotion` and its two kinds
//! ([ADR i0645](../../../../docs/adr/i0645-thrown-potions-burst-in-the-kernel.md)).

use orewyn_shared::world::behaviour::{BlockView, Effect as Cued, Pos};
use orewyn_shared::world::physics::Aabb;

use super::{Shot, Struck, Thrown};
use crate::kernel::blocks::effects::Cue;
use crate::kernel::blocks::write::Editor;
use crate::kernel::combat::{Potion, splash_duration, splash_scale};
use crate::kernel::melee::Projectile;
use crate::kernel::partition::Position;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::EffectInstance;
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

    /// The potion of `shot` bursts where it is, having hit `target` or a block.
    pub(super) fn burst(&mut self, world: &str, shot: &Shot, target: Option<EntityId>) {
        let Some(potion) = shot.potion.as_deref() else {
            return;
        };
        let at = shot.flight.position;
        if potion.is_water() {
            self.extinguish_around(world, shot);
        }
        if !potion.effects.is_empty() {
            if shot.kind == Thrown::LingeringPotion {
                let under = target.and_then(|t| self.feet_of(t)).unwrap_or(at);
                self.leave_cloud(world, under, shot.owner, potion);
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
        let player = self.parts.positions.get(&target).map(Position::block);
        player.or_else(|| self.entities.all.get(&target).map(|e| e.position))
    }

    /// The players whose box is within reach of the potion, with it.
    fn around(&self, world: &str, body: &Aabb) -> Vec<(EntityId, Aabb)> {
        let mut reach = *body;
        for (axis, range) in RANGE.iter().enumerate() {
            if let (Some(min), Some(max)) = (reach.min.get_mut(axis), reach.max.get_mut(axis)) {
                *min -= range;
                *max += range;
            }
        }
        let players = self.players.values();
        players
            .filter_map(|&p| Some((p, self.player_box(world, p)?)))
            .filter(|(_, body)| reach.intersects(body))
            .collect()
    }

    /// Gives every player near the burst its effects, the more the nearer.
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
                    self.living(player).add_effect(given);
                }
            }
        }
    }

    /// An instant effect of a potion at `from`, at `scale` of its strength.
    pub(crate) fn instant(
        &mut self,
        player: EntityId,
        owner: Option<EntityId>,
        from: [f64; 3],
        effect: &EffectInstance,
        scale: f64,
    ) {
        use crate::kernel::combat::EffectAction;
        let living = self.living(player);
        match living.instant_effect(effect.effect, effect.amplifier, Some(scale)) {
            Some(EffectAction::Heal(amount)) => living.heal(amount),
            Some(EffectAction::Feed(points)) => {
                self.fighter(player).hunger.food.eat(points, 1.0);
            }
            Some(EffectAction::Magic(amount)) => {
                let at = self.feet_of(player).unwrap_or(from);
                let hurt = Projectile {
                    attacker: owner,
                    // The knockback is away from where the potion is.
                    velocity: [at[0] - from[0], 0.0, at[2] - from[2]],
                    kind: "indirect_magic",
                    amount,
                    knocks_back: false,
                    shove: None,
                };
                self.projectile_hit(player, &hurt);
            }
            _ => {}
        }
    }

    /// A water bottle puts out the players near it.
    fn extinguish_around(&mut self, world: &str, shot: &Shot) {
        let from = shot.flight.position;
        for (player, _) in self.around(world, &shot.flight.body()) {
            let near = self.feet_of(player).is_some_and(|at| {
                let apart: f64 = at.iter().zip(from).map(|(a, b)| (a - b).powi(2)).sum();
                apart < RANGE_SQUARED
            });
            if near {
                let fire = &mut self.exposure(player).fire;
                *fire = (*fire).min(0);
            }
        }
    }

    /// A water bottle that hits a block puts out the fire, candles and campfires at the face
    /// it hit, beside it and behind it.
    pub(super) fn douse_fires(&mut self, world: &str, struck: Struck, velocity: [f64; 3]) {
        #[expect(clippy::cast_possible_truncation, reason = "a block coordinate")]
        let mut face =
            [0, 1, 2].map(|a| (struck.point[a] - velocity[a].signum() * 1.0e-7).floor() as i32);
        // ponytail: a face inside its block, as the top of a campfire, is taken to be the
        // one that the potion flew at most; upgrade path: the clip tells the face.
        if face == struck.block {
            let axis = (0..3).max_by(|&a, &b| velocity[a].abs().total_cmp(&velocity[b].abs()));
            let axis = axis.unwrap_or(1);
            if let Some(v) = face.get_mut(axis) {
                *v -= if velocity[axis] > 0.0 { 1 } else { -1 };
            }
        }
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
