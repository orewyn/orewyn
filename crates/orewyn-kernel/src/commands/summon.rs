//! `summon`: puts a mob or a lightning bolt into the sender's world.
//!
//! `ponytail:` only mobs and lightning. Of the data of a mob, its looks, name and gear run,
//! the `Age` of a baby animal, the `Owner`, `Sitting`, `Trusting` and `InLove` of an animal, and `IsBaby` and `CanBreakDoors` of a zombie, and the `Tags` of any of them; the rest is kept and saved with it, as a
//! spawn egg's. Upgrade path: the other entity types and what the kernel runs of saved mobs.

use orewyn_shared::world::spawning::Looks;

use crate::model::command::Invocation;
use crate::model::item::SummonData;

use super::Source;
use crate::kernel::lightning::Cause;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

pub(super) fn summon(st: &mut State, by: &Source, i: &Invocation) {
    let at = match i.args.get("pos") {
        Some(text) => st.vec3(by, text, true),
        None => Some(by.position),
    };
    let Some(at) = at else {
        return st.reply(by, "Not a position");
    };
    if !spawnable(at) {
        return st.reply(by, "Invalid position for summon");
    }
    let entity = i.arg("entity");
    let kind = entity.strip_prefix("minecraft:").unwrap_or(entity);
    let world = by.world.clone();
    let data = match i.args.get("data").map(|d| SummonData::parse(d)) {
        None => None,
        Some(Some(data)) => Some(data),
        Some(None) => return st.reply(by, "Invalid data"),
    };
    let trap = data.as_ref().is_some_and(|d| d.trap);
    if trap && kind == "skeleton_horse" {
        // Of its data, the trap itself and the tags run.
        if let Some((horse, data)) = st.set_trap(&world, at).zip(data) {
            st.entities.tags.take_from(horse, data.nbt);
        }
    } else if kind == "lightning_bolt" {
        if data.is_some() {
            return st.reply(by, "Unable to summon entity: its data is not supported");
        }
        st.lightning_strikes(&world, at, Cause::Command);
    } else {
        // As vanilla, one summoned with data gets none of the random looks of a new mob.
        let looks = data.as_ref().map(|_| Looks::default());
        let Some(id) = st.add_made(&world, kind, at, 0.0, looks) else {
            return st.reply(by, "Unable to summon entity");
        };
        if let Some(data) = data {
            apply(st, id, kind, data);
        }
    }
    st.success(by, &format!("Summoned new {}", title(kind)));
}

/// Gives the summoned mob `id` what its data says.
fn apply(st: &mut State, id: EntityId, kind: &str, data: SummonData) {
    // Both horns first, so that the data may say otherwise.
    if kind == "goat" {
        st.horn_goat(id);
    }
    if kind == "zombie" {
        st.set_zombie(id, data.baby, data.breaks_doors);
    }
    if let Some(age) = data.age {
        st.set_young(id, age);
    }
    st.wear(id, kind, data.nbt);
    // After its looks, which the flags of a tamed one add to.
    st.set_bond(id, data.tame, data.love);
}

/// Whether vanilla lets an entity be summoned at `at`.
fn spawnable([x, y, z]: [f64; 3]) -> bool {
    let within = |v: f64, limit: f64| v >= -limit && v < limit;
    within(x, 30_000_000.0) && within(y, 20_000_000.0) && within(z, 30_000_000.0)
}

/// The English name of an entity type from its ID, which is its name for every mob.
fn title(kind: &str) -> String {
    let words = kind.split('_').map(|word| {
        let mut letters = word.chars();
        let first = letters.next().map(|c| c.to_ascii_uppercase());
        first.into_iter().chain(letters).collect::<String>()
    });
    words.collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_entity_is_named_after_its_id() {
        assert_eq!(title("lightning_bolt"), "Lightning Bolt");
        assert_eq!(title("pig"), "Pig");
    }

    #[test]
    fn a_position_outside_the_world_takes_no_summon() {
        assert!(spawnable([0.0, 64.0, -30_000_000.0]));
        for at in [[0.0, 1e300, 0.0], [3e7, 0.0, 0.0], [f64::NAN, 0.0, 0.0]] {
            assert!(!spawnable(at), "{at:?}");
        }
    }
}
