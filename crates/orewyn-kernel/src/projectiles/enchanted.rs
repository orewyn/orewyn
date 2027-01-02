//! What the enchantments of a bow or a crossbow give a shot.

use orewyn_shared::world::behaviour::{BlockView, Pos};
use orewyn_shared::world::game_rules::MOB_GRIEFING;
use orewyn_shared::world::physics::Physics;

use super::launch::RADIANS;
use super::{Enchanted, Shot, step::Blocks};
use crate::kernel::blocks::write::Editor;
use crate::kernel::chunks::WorldChunks;
use crate::kernel::combat::{Shooting, cos, sin};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::MetadataValue;
use crate::model::item::ItemStack;

/// The metadata indexes of the flags that every entity has and of an arrow's piercing.
pub(super) const SHARED: u8 = 0;
const PIERCING: u8 = 9;
pub(super) const ON_FIRE: i8 = 1;

/// `way` turned by `degrees` around the upward axis of a look.
pub(super) fn turned(way: [f64; 3], [yaw, pitch]: [f32; 2], degrees: f32) -> [f64; 3] {
    if degrees == 0.0 {
        return way;
    }
    let (yaw, pitch) = (yaw * RADIANS, (pitch - 90.0) * RADIANS);
    let up_x = f64::from(-sin(f64::from(yaw)) * cos(f64::from(pitch)));
    let up_y = f64::from(-sin(f64::from(pitch)));
    let up_z = f64::from(cos(f64::from(yaw)) * cos(f64::from(pitch)));
    let [east, up, south] = way;
    let across = [
        up_y * south - up_z * up,
        up_z * east - up_x * south,
        up_x * up - up_y * east,
    ];
    let angle = f64::from(degrees * RADIANS);
    let (aside, ahead) = (f64::from(sin(angle)), f64::from(cos(angle)));
    [0, 1, 2].map(|a| way[a] * ahead + across[a] * aside)
}

/// The turns of the arrows of one shot, the middle one first, as vanilla orders them.
pub(super) fn turns(projectiles: u8, spread: f32) -> impl Iterator<Item = f32> {
    let step = if projectiles > 1 {
        2.0 * spread / (f32::from(projectiles) - 1.0)
    } else {
        0.0
    };
    let offset = f32::from(projectiles.saturating_sub(1) % 2) * step / 2.0;
    (0..projectiles).map(move |i| {
        let side = if i % 2 == 0 { 1.0 } else { -1.0 };
        offset + side * f32::from(i.div_ceil(2)) * step
    })
}

impl Enchanted {
    pub fn of(shooting: &Shooting) -> Self {
        Self {
            damage: shooting.damage,
            knockback: shooting.knockback,
            burning: shooting.burns,
            piercing: shooting.piercing,
            passed: Vec::new(),
            loyalty: shooting.loyalty,
            returning: false,
            channeling: shooting.channeling,
        }
    }

    /// What clients are told of the arrow.
    pub(super) fn metadata(&self) -> Vec<(u8, MetadataValue)> {
        let mut told = Vec::new();
        if self.burning {
            told.push((SHARED, MetadataValue::Byte(ON_FIRE)));
        }
        if self.piercing > 0 {
            let level = i8::try_from(self.piercing).unwrap_or(i8::MAX);
            told.push((PIERCING, MetadataValue::Byte(level)));
        }
        told
    }
}

impl Shot {
    /// Whether an arrow has flown through `entity` already.
    pub(super) fn has_passed(&self, entity: EntityId) -> bool {
        let passed = self.arrow.as_ref().map(|a| &a.enchanted.passed);
        passed.is_some_and(|p| p.contains(&entity))
            || self.wait.passed.contains(&entity)
            || self.wait.thrown_back == Some(entity)
    }
}

impl State {
    /// What the weapon `held` shoots.
    pub(super) fn shooting(&self, held: &ItemStack) -> Shooting {
        let on = self.enchantments_of(held);
        let data = self.player_settings.combat.as_ref();
        data.map(|d| d.enchantments.shooting(&on))
            .unwrap_or_default()
    }

    /// Water and powder snow put a burning arrow out. It takes the powder snow that it
    /// flew through since `from` away where mobs may change blocks, unless a plugin claims
    /// it: that one is told instead.
    pub(super) fn douse(&mut self, id: EntityId, world: &str, shot: &mut Shot, from: [f64; 3]) {
        let Some(arrow) = shot.arrow.as_mut().filter(|a| a.enchanted.burning) else {
            return;
        };
        let Some(chunks) = self.chunks.get_mut(world) else {
            return;
        };
        let physics: Option<&dyn Physics> = chunks.providers.physics.as_deref();
        let wet = physics.is_some_and(|p| p.wet(&Blocks(chunks), shot.flight.body()));
        let snow = powder_snow(chunks, from, shot.flight.position);
        let griefs = chunks.game_rules().bool(MOB_GRIEFING);
        if wet || snow.is_some() {
            arrow.enchanted.burning = false;
            if let Some(e) = self.entities.all.get_mut(&id) {
                e.describe(vec![(SHARED, MetadataValue::Byte(0))]);
            }
        }
        if let Some(at) = snow {
            self.melted_by_arrow(id, world, at, griefs);
        }
    }

    /// Gives the snow that put an arrow out to the plugin that claims it, and else takes it
    /// away where mobs may change blocks.
    fn melted_by_arrow(&mut self, id: EntityId, world: &str, at: Pos, griefs: bool) {
        if self.doused(world, at, id, griefs) {
            self.run_douses();
        } else if griefs && let Some(chunks) = self.chunks.get_mut(world) {
            let changed = self.blocks.changed.entry(world.to_owned()).or_default();
            Editor::new(chunks, changed).remove_broken(at);
        }
    }
}

/// The first powder snow on the way from one point to another.
///
/// `ponytail:` points a quarter block apart, so a path that only cuts a corner is missed.
/// Upgrade path: walk the cells of the line.
fn powder_snow(chunks: &WorldChunks, from: [f64; 3], to: [f64; 3]) -> Option<Pos> {
    let far = (0..3).map(|a| (to[a] - from[a]).abs()).fold(0.0, f64::max);
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a few blocks"
    )]
    let steps = (far * 4.0).ceil().max(1.0) as u32;
    (0..=steps)
        .map(|step| {
            let part = f64::from(step) / f64::from(steps);
            #[expect(
                clippy::cast_possible_truncation,
                reason = "a block coordinate; saturates"
            )]
            let at = [0, 1, 2].map(|a| (from[a] + (to[a] - from[a]) * part).floor() as i32);
            at
        })
        .find(|&at| {
            let name = chunks
                .state(at)
                .and_then(|s| chunks.registry()?.block_name(s).map(str::to_owned));
            name.as_deref() == Some("minecraft:powder_snow")
        })
}
