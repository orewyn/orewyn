//! `summon`: puts a mob or a lightning bolt into the sender's world.
//!
//! `ponytail:` only mobs and lightning, and of the data only `{}`, `{SkeletonTrap:1b}` and
//! `IsScreamingGoat` of a goat. Upgrade path: the other entity types and the rest of the data of
//! `summon`.

use orewyn_shared::world::spawning::Looks;

use crate::model::command::Invocation;

use super::Source;
use crate::kernel::lightning::Cause;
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
    // The only data that means something yet: the horse that waits for a player, and the
    // goat that screams.
    let data: String = i.args.get("data").map_or_else(String::new, |d| {
        d.chars().filter(|c| !c.is_whitespace()).collect()
    });
    if data == "{SkeletonTrap:1b}" && kind == "skeleton_horse" {
        st.set_trap(&world, at);
    } else if let ("goat", Some(screams)) = (kind, screaming(&data)) {
        if !st.summon_goat(&world, at, screams) {
            return st.reply(by, "Unable to summon entity");
        }
    } else if data == "{}" {
        // As vanilla, one summoned with data gets none of the random looks of a new mob.
        let looks = Some(Looks::default());
        if st.add_made(&world, kind, at, 0.0, looks).is_none() {
            return st.reply(by, "Unable to summon entity");
        }
    } else if !data.is_empty() {
        return st.reply(by, "Unable to summon entity: its data is not supported");
    } else if kind == "lightning_bolt" {
        st.lightning_strikes(&world, at, Cause::Command);
    } else if st.add_lasting(&world, kind, at, 0.0).is_none() {
        return st.reply(by, "Unable to summon entity");
    }
    st.success(by, &format!("Summoned new {}", title(kind)));
}

/// What the data says of a goat's voice, when that is all it says.
fn screaming(data: &str) -> Option<bool> {
    match data {
        "{IsScreamingGoat:1b}" => Some(true),
        "{IsScreamingGoat:0b}" => Some(false),
        _ => None,
    }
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
