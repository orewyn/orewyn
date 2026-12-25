//! The builders accept exactly the kinds that their fields allow.

use alloc::vec::Vec;
use proptest::prelude::*;

use super::life::{DEATH_FIELDS, PlayerDeath, PlayerRespawn, RESPAWN_FIELDS};
use super::player::{JOIN_FIELDS, LOGIN_FIELDS, MOVE_FIELDS};
use super::portal::{PORTAL_FIELDS, PlayerPortal};
use super::status::PING_FIELDS;
use super::{
    Decisions, Modifier, PlayerJoin, PlayerLogin, PlayerMove, SampleEntry, StatusPing, Step,
};
use crate::text::Text;

fn ping(pick: u8, n: u32) -> Decisions<StatusPing> {
    let d = Decisions::new();
    match pick % 16 {
        0 => d.set_motd("a"),
        1 => d.override_motd("a"),
        2 => d.set_version_name("v"),
        3 => d.override_version_name("v"),
        4 => d.set_protocol(1),
        5 => d.override_protocol(1),
        6 => d.set_online(n),
        7 => d.override_online(n),
        8 => d.modify_online(Modifier::Plus(1.0)),
        9 => d.set_max(n),
        10 => d.override_max(n),
        11 => d.modify_max(Modifier::Times(2.0)),
        12 => d.add_sample(SampleEntry::line("x")),
        13 => d.remove_sample(SampleEntry::line("x")),
        14 => d.set_favicon(Vec::new()),
        _ => d.override_favicon(Vec::new()),
    }
}

fn accepted(fields: &[super::decisions::FieldDef], d: &[super::Decision]) -> bool {
    d.iter().all(|x| {
        fields
            .iter()
            .find(|f| f.field == x.field)
            .is_some_and(|f| f.accepts(x.op.kind()))
    })
}

proptest! {
    #[test]
    fn every_ping_builder_makes_a_kind_that_its_field_accepts(pick in 0u8..16, n in any::<u32>()) {
        let d = ping(pick, n);
        prop_assert_eq!(d.len(), 1);
        prop_assert!(accepted(PING_FIELDS, d.as_slice()));
    }
}

#[test]
fn login_and_join_builders_make_accepted_kinds() {
    let login = Decisions::<PlayerLogin>::new()
        .cancel()
        .allow()
        .set_reason("no")
        .override_reason(Text::plain("no"));
    assert!(accepted(LOGIN_FIELDS, login.as_slice()));
    let join = Decisions::<PlayerJoin>::new()
        .transform_tab_header(Step::Color("gold".into()))
        .transform_tab_footer(Step::Prefix(Text::plain("x")));
    assert!(accepted(JOIN_FIELDS, join.as_slice()));
    let movement = Decisions::<PlayerMove>::new().cancel().allow();
    assert!(accepted(MOVE_FIELDS, movement.as_slice()));
}

#[test]
fn a_value_field_does_not_accept_add() {
    let motd = PING_FIELDS.iter().find(|f| f.field == "motd");
    assert!(motd.is_some_and(|f| !f.accepts(super::Kind::Add)));
}

#[test]
fn portal_builders_make_accepted_kinds() {
    let d = Decisions::<PlayerPortal>::new()
        .cancel()
        .allow()
        .set_target("orewyn:end")
        .override_target("orewyn:end");
    assert!(accepted(PORTAL_FIELDS, d.as_slice()));
}

#[test]
fn death_and_respawn_builders_make_accepted_kinds() {
    let death = Decisions::<PlayerDeath>::new()
        .cancel()
        .allow()
        .set_keep_inventory(true)
        .override_keep_inventory(false);
    assert!(accepted(DEATH_FIELDS, death.as_slice()));
    let respawn = Decisions::<PlayerRespawn>::new()
        .cancel()
        .allow()
        .set_respawn_world("orewyn:end")
        .override_respawn_world("orewyn:end");
    assert!(accepted(RESPAWN_FIELDS, respawn.as_slice()));
}
