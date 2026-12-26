//! What plugins decide about a blow: `orewyn:player/damage` and
//! `orewyn:world/entity-damage`.

use crate::kernel::combat::PendingHit;
use crate::kernel::entities::event_entity;
use crate::kernel::events::chain::{Applied, New};
use crate::kernel::events::resolve::Resolution;
use crate::kernel::events::wire::{Body, DamageCall, Datum};
use crate::kernel::tick::State;
use crate::plugin::contracts::Handle;

use super::blow::Blow;
use super::hurt::{DAMAGE, MOB_DAMAGE};

/// The stage fields are thousandths, as events carry no floats.
const MILLI: f32 = 1000.0;
/// The player of a blow on a mob: a handle that is never live.
const NOBODY: Handle = Handle {
    slot: u32::MAX,
    generation: 0,
};

impl State {
    /// The events of the blows that the last tick held back.
    pub(crate) fn damage_events(&mut self) -> Vec<New> {
        std::mem::take(&mut self.melee.asked)
            .into_iter()
            .filter_map(|blow| self.damage_event(blow))
            .collect()
    }

    fn damage_event(&mut self, blow: Blow) -> Option<New> {
        let data = self.player_settings.combat.clone()?;
        let (event, hit, world, region, mob) = if let Some(mut mob) = self.mob_at(blow.target) {
            let hit = self.prepare_wound(&data, &mut mob, &blow)?;
            let [x, _, z] = mob.position;
            #[expect(clippy::cast_possible_truncation, reason = "a block position")]
            let (x, z) = (x.floor() as i32, z.floor() as i32);
            let region = self.parts.region_at(&mob.world, x, z);
            let entity = self.entities.all.get(&blow.target).and_then(event_entity)?;
            (MOB_DAMAGE, hit, mob.world, region, Some(entity))
        } else {
            let hit = self.prepare_blow(&blow)?;
            let world = self.members.get(&blow.target)?.clone();
            let region = self.parts.region_of(blow.target).map(|(_, k)| *k);
            (DAMAGE, hit, world, region, None)
        };
        self.melee.numbered += 1;
        let seq = self.melee.numbered;
        let s = hit.stages;
        let call = DamageCall {
            player: if mob.is_some() {
                NOBODY
            } else {
                self.handles.ensure(blow.target)
            },
            mob,
            // The event names players only.
            attacker: blow
                .attacker
                .filter(|a| self.members.contains_key(a))
                .map(|a| self.handles.ensure(a)),
            kind: format!("minecraft:{}", data.damage_type(blow.source.kind)?.name),
            seq,
            damage: milli(s.damage),
            armor: milli(s.armor),
            toughness: milli(s.toughness),
            armor_effectiveness: milli(s.armor_effectiveness),
            resistance: i64::from(s.resistance),
            protection: milli(s.protection),
            absorption: milli(s.absorption),
        };
        self.melee.waiting.insert(seq, blow);
        Some(New {
            event: event.to_owned(),
            world,
            region,
            body: Body::Damage(call),
            reply: None,
        })
    }

    /// Lands a blow that nothing cancelled, with the stages that the plugins settled on.
    pub(crate) fn apply_damage(&mut self, call: &DamageCall, res: &Resolution) -> Applied {
        let Some(blow) = self.melee.waiting.remove(&call.seq) else {
            return Applied::Refused("the blow is gone".to_owned());
        };
        if call.mob.is_none() {
            self.land(&blow, Some((call, res)));
            return Applied::Ok(Vec::new());
        }
        let data = self.player_settings.combat.clone();
        match data.zip(self.mob_at(blow.target)) {
            Some((data, mob)) => {
                self.land_wound(&data, mob, &blow, Some((call, res)));
                Applied::Ok(Vec::new())
            }
            None => Applied::Refused("the mob is gone".to_owned()),
        }
    }

    /// A cancelled blow is forgotten.
    pub(crate) fn drop_damage(&mut self, call: &DamageCall) {
        self.melee.waiting.remove(&call.seq);
    }
}

#[expect(clippy::cast_possible_truncation, reason = "bounded game numbers")]
fn milli(value: f32) -> i64 {
    (value * MILLI).round() as i64
}

/// Puts the decided stages into the hit. A field that nobody decided keeps its value.
pub(crate) fn decide(hit: &mut PendingHit, call: &DamageCall, res: &Resolution) {
    let stages = &mut hit.stages;
    for field in &res.fields {
        let Some(&Datum::Int(value)) = field.values.first() else {
            continue;
        };
        #[expect(clippy::cast_precision_loss, reason = "clamped by the field's bounds")]
        let real = value as f32 / MILLI;
        match field.field.as_str() {
            "damage" if value != call.damage => stages.damage = real,
            "armor" if value != call.armor => stages.armor = real,
            "toughness" if value != call.toughness => stages.toughness = real,
            "armor-effectiveness" if value != call.armor_effectiveness => {
                stages.armor_effectiveness = real;
            }
            "resistance" => stages.resistance = u32::try_from(value).unwrap_or(0),
            "protection" if value != call.protection => stages.protection = real,
            "absorption" if value != call.absorption => stages.absorption = real,
            _ => {}
        }
    }
}
