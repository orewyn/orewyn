//! The enchantments that a fight reads off the held and worn items, and what they do
//! after a hit: fire aspect sets the victim alight, thorns hurts the attacker back.

use orewyn_shared::world::ticks::TickRandom;

use crate::model::EquipmentSlot;

use crate::kernel::combat::{Cause, Enchantment, Source};
use crate::kernel::region::Position;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::tick::world::Held;

use super::blow::Blow;
use crate::kernel::inventory::enchantments::ARMOR;

/// The durability that a piece loses when its thorns hurt.
const THORNS_WEAR: u32 = 2;

impl State {
    /// The share of a burning time that the worn enchantments change, such as -0.6.
    fn burning_change(&self, player: EntityId) -> f32 {
        let Some(data) = &self.player_settings.combat else {
            return 0.0;
        };
        let mut change = 0.0;
        for slot in ARMOR {
            for on in self.enchantments_in(player, slot) {
                let changes = data.enchantments.modifiers(on, "armor");
                let burning = changes.iter().filter(|(name, _)| name == "burning_time");
                #[expect(clippy::cast_possible_truncation, reason = "a small share")]
                let amounts = burning.map(|(_, modifier)| modifier.amount as f32);
                change += amounts.sum::<f32>();
            }
        }
        change
    }

    /// What the enchantments of both do after a blow that hurt.
    pub(super) fn after_hit(&mut self, blow: &Blow) {
        // Vanilla runs the enchantments of an attack, not those of a `damage` command.
        let attacker = blow.attacker.filter(|_| !blow.commanded);
        let (Some(attacker), Some(data)) = (attacker, self.player_settings.combat.clone()) else {
            return;
        };
        let kind = data.damage_type(blow.source.kind).map(|k| k.name.as_str());
        let direct = matches!(
            kind,
            Some("player_attack" | "mace_smash" | "spear" | "mob_attack")
        );
        // An arrow returns thorns too; nothing else that hurts is an attack.
        if !direct && kind != Some("arrow") {
            return;
        }
        if direct {
            let seconds: f32 = self
                .enchantments_in(attacker, EquipmentSlot::MainHand)
                .into_iter()
                .map(|e| data.enchantments.ignite_seconds(e))
                .sum();
            self.ignite(blow.target, seconds);
        }
        if kind == Some("mace_smash") {
            let at = self
                .activity
                .positions
                .get(&blow.target)
                .map(Position::block);
            let on_ground = self.bodies.get(&blow.target).is_some_and(|b| b.on_ground);
            if let Some(at) = at {
                self.after_smash(attacker, blow.target, (at, on_ground));
            }
        }
        let worn: Vec<(EquipmentSlot, Enchantment)> = ARMOR
            .into_iter()
            .flat_map(|slot| {
                let on = self.enchantments_in(blow.target, slot);
                on.into_iter().map(move |on| (slot, on))
            })
            .collect();
        let (Some(from), Some(thorns)) = (
            self.activity
                .positions
                .get(&blow.target)
                .map(Position::block),
            data.kind("thorns"),
        ) else {
            return;
        };
        for (piece, (slot, on)) in (0_u64..).zip(worn) {
            let Some((chance, (least, most))) = data.enchantments.thorns(on) else {
                continue;
            };
            let mut random = TickRandom::new(&[self.tick, attacker.0, blow.target.0, piece]);
            if unit(&mut random) >= chance {
                continue;
            }
            let damage = least + unit(&mut random) * (most - least);
            let source = Source {
                cause: Cause::Player,
                position: Some(from),
                ..Source::environment(thorns)
            };
            let mut back = Blow::new(attacker, source, damage);
            back.attacker = Some(blow.target);
            self.strike_back(blow.target, back);
            self.wear_worn(blow.target, slot, THORNS_WEAR);
        }
    }

    /// Lands the thorns of `wearer`. An attacker in another world is hurt when the step
    /// ends, since the part of this world does not hold them.
    pub(crate) fn strike_back(&mut self, wearer: EntityId, back: Blow) {
        let attacker = back.target;
        let here =
            self.members.contains_key(&attacker) || self.entities.all.get(&attacker).is_some();
        match self.members.get(&wearer).filter(|_| !here).cloned() {
            Some(world) => self.at_step_end(&world, Held::Strike(Box::new(back))),
            None => self.strike(back),
        }
    }

    /// Sets a player alight for `seconds`, shortened by fire protection. A longer fire
    /// stays.
    pub(crate) fn ignite(&mut self, player: EntityId, seconds: f32) {
        // Only players burn: a mob has no fire yet.
        if seconds <= 0.0 || !self.members.contains_key(&player) {
            return;
        }
        let change = self.burning_change(player);
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a few hundred ticks at most"
        )]
        let ticks = (seconds * 20.0 * (1.0 + change).max(0.0)).ceil() as i32;
        let exposure = self.exposure(player);
        exposure.fire = exposure.fire.max(ticks);
    }
}

/// A float in `0..1`.
#[expect(clippy::cast_precision_loss, reason = "24 bits fit a float")]
fn unit(random: &mut TickRandom) -> f32 {
    (random.next_u64() >> 40) as f32 / (1_u32 << 24) as f32
}
