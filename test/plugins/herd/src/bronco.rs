//! A donkey that is tamed by riding: it throws off a rider who holds a stick and gives in to
//! one who holds sugar. It gives itself its values: those between its parents', else by where
//! it stands.

use orewyn::chunks::mobs::{MobAction, MobAttributes, MobMind, MobSenses, MobWorld};

/// What a donkey west of [`EAST`] has, and one east of it.
const SLOW: MobAttributes = MobAttributes {
    speed: 0.1,
    jump: 0.5,
    health: 15.0,
    strength: 0,
};
const FAST: MobAttributes = MobAttributes {
    speed: 0.3,
    jump: 1.0,
    health: 30.0,
    strength: 0,
};
const EAST: f64 = 4.5;

#[derive(Debug)]
pub(crate) struct Bronco;

impl MobMind for Bronco {
    fn tick(&mut self, senses: MobSenses<'_>, _: &mut dyn MobWorld) -> MobAction {
        let rider_holds = |item| {
            (senses.players.iter())
                .any(|p| p.held[0].as_deref() == Some(item) && senses.riders.first() == Some(&p.id))
        };
        let born = senses.parents.map(|[a, b]| MobAttributes {
            speed: f64::midpoint(a.speed, b.speed),
            jump: f64::midpoint(a.jump, b.jump),
            health: f32::midpoint(a.health, b.health),
            strength: 0,
        });
        let found = if senses.feet[0] < EAST { SLOW } else { FAST };
        let mate = (senses.peers.iter())
            .find(|p| senses.in_love && p.in_love && p.id != senses.id)
            .map(|p| p.id);
        MobAction {
            attributes: senses.attributes.is_none().then(|| born.unwrap_or(found)),
            tames: !senses.tamed && rider_holds("minecraft:sugar"),
            throws: !senses.tamed && rider_holds("minecraft:stick"),
            mate,
            ..MobAction::facing(0.0)
        }
    }
}
