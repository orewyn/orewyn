//! What a step tells of a player of another world.

use std::sync::{Arc, Mutex};

use orewyn_shared::world::BlockPos;
use orewyn_shared::world::vibrations::{Listener, Vibration};

use super::Watched;
use crate::kernel::Shared;
use crate::kernel::combat::{DamageKind, Outcome, Resolved, Source};
use crate::kernel::melee::Blow;
use crate::kernel::presence::away::tests::{AWAY, HERE, leave, two_worlds};
use crate::kernel::tick::State;
use crate::model::{
    AdvancementReads, AdvancementScreen, AdvancementState, Deed, Doer, Earned, GameMode,
    PlayerAdvancements,
};

/// A view of advancements that holds none.
struct Nothing;

impl AdvancementReads for Nothing {
    fn state(&self, _: &str) -> Option<AdvancementState> {
        None
    }
}

type Told = Arc<Mutex<Vec<Deed>>>;

/// Advancements that keep what they are told.
struct Record(Told);

impl PlayerAdvancements for Record {
    fn happen(&mut self, _: &Doer, deed: &Deed) -> Vec<Earned> {
        self.0.lock().unwrap().push(deed.clone());
        Vec::new()
    }

    fn grant(&mut self, _: &str, _: Option<&str>) -> Result<Vec<Earned>, String> {
        Ok(Vec::new())
    }

    fn revoke(&mut self, _: &str, _: Option<&str>) -> Result<bool, String> {
        Ok(false)
    }

    fn state(&self, _: &str) -> Option<AdvancementState> {
        None
    }

    fn frozen(&mut self) -> Arc<dyn AdvancementReads> {
        Arc::new(Nothing)
    }

    fn screen(&mut self) -> Option<AdvancementScreen> {
        None
    }

    fn save(&self) -> Result<(), String> {
        Ok(())
    }
}

/// Runs `step` in the part of world `a` with the player of world `b` away, ends the step and
/// gives what that player's advancements were told during it and after it.
fn away_in_a_step(step: impl FnOnce(&mut State)) -> (Vec<Deed>, Vec<Deed>) {
    let mut st = two_worlds();
    let told = Told::default();
    let watched = Watched {
        progress: Shared::new(Box::new(Record(Arc::clone(&told)))),
        slots: Vec::new(),
        inside: [None; 2],
        last: None,
        left_overworld: None,
        levitating: None,
        seats: None,
        entered_lava: None,
        functions: Vec::new(),
    };
    st.advancements.insert(AWAY, watched);
    st.note_players();
    let (players, worlds, entities) = leave(&mut st);
    st.staged
        .fill(&mut st.store, std::iter::once(&"a".to_owned()));
    st.staged.begin(&st.store);
    step(&mut st);
    let during = told.lock().unwrap().clone();
    st.join_players(players);
    st.join_worlds(worlds);
    st.join_entities(entities);
    st.staged.apply(&mut st.store, &st.handles);
    st.apply_held();
    let after = told.lock().unwrap().clone();
    (during, after)
}

#[test]
fn a_deed_of_a_player_elsewhere_is_told_when_the_step_ends() {
    let (during, after) = away_in_a_step(|st| st.deed(AWAY, || Deed::AvoidedVibration));
    assert_eq!(during, []);
    assert_eq!(after, [Deed::AvoidedVibration]);
}

#[test]
fn a_hit_by_a_shooter_elsewhere_is_told() {
    let (_, after) = away_in_a_step(|st| {
        let source = Source::environment(DamageKind::default());
        let mut blow = Blow::new(HERE, source, 1.0);
        blow.attacker = Some(AWAY);
        let outcome = Outcome {
            resolved: Resolved::default(),
            died: false,
            knockback: false,
            exhaustion: 0.0,
            success: true,
        };
        st.hit_deeds(&blow, &outcome, false);
    });
    assert!(matches!(
        after.as_slice(),
        [Deed::Hit {
            struck: Some(_),
            ..
        }]
    ));
}

#[test]
fn a_kill_by_a_shooter_elsewhere_is_told() {
    let (_, after) = away_in_a_step(|st| {
        let victim = st.deed_entity(HERE).unwrap();
        st.kill_deeds(AWAY, victim, Source::environment(DamageKind::default()));
    });
    assert!(matches!(after.as_slice(), [Deed::Killed { .. }]));
}

#[test]
fn a_sneaking_player_elsewhere_is_told_of_the_vibration_that_they_did_not_make() {
    let (_, after) = away_in_a_step(|st| {
        let listener = Listener::block(1, BlockPos { x: 0, y: 0, z: 0 });
        st.vibrations.listen("a", listener);
        // A player without a client counts as a spectator, who makes no vibration.
        st.worlds.place(AWAY, "b");
        st.worlds
            .set_client(AWAY, |row| row.mode = GameMode::Survival);
        st.vibrate("a", Vibration::Step, [0.5; 3], Some(AWAY), &[]);
    });
    assert_eq!(after, [Deed::AvoidedVibration]);
}
