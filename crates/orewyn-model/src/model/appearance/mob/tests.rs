#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use orewyn_shared::world::tag::{Compound, Tag};

use super::mob_looks;
use crate::model::{Metadata, MetadataValue};

fn look(key: &str, tag: Tag) -> Compound {
    Compound::from([(key.to_owned(), tag)])
}

fn name(n: &str) -> Tag {
    Tag::String(n.to_owned())
}

fn bytes(value: i8) -> Vec<Metadata> {
    vec![(18, MetadataValue::Byte(value))]
}

#[test]
fn a_key_keeps_the_bits_that_other_keys_set() {
    // A sheared white sheep that turns red stays sheared, and grows its wool back red.
    let red = mob_looks("sheep", &bytes(0x10), &look("color", name("red"))).unwrap();
    assert_eq!(red, bytes(0x1e));
    let grown = mob_looks("sheep", &red, &look("sheared", Tag::Byte(0))).unwrap();
    assert_eq!(grown, bytes(0x0e));
    // What it shows already changes nothing.
    let again = mob_looks("sheep", &grown, &look("color", name("red"))).unwrap();
    assert!(again.is_empty());
}

#[test]
fn what_the_type_does_not_have_is_refused() {
    for (kind, key, tag) in [
        ("cow", "collar_color", name("red")),
        ("cow", "variant", name("ashen")),
        ("cow", "pose", name("flying")),
        ("cow", "baby", Tag::Byte(1)),
        ("slime", "size", Tag::Int(4)),
        ("sheep", "color", Tag::Int(1)),
    ] {
        let refused = mob_looks(kind, &[], &look(key, tag));
        assert_eq!(refused, Err(key.to_owned()), "{kind} {key}");
    }
}

#[test]
fn a_polar_bear_stands_up_and_comes_down() {
    let up = mob_looks("polar_bear", &[], &look("standing", Tag::Byte(1))).unwrap();
    assert_eq!(up, vec![(18, MetadataValue::Bool(true))]);
    let down = mob_looks("polar_bear", &up, &look("standing", Tag::Byte(0))).unwrap();
    assert_eq!(down, vec![(18, MetadataValue::Bool(false))]);
}

#[test]
fn a_pufferfish_puffs_up_to_two() {
    let full = mob_looks("pufferfish", &[], &look("puff_state", Tag::Int(2))).unwrap();
    assert_eq!(full, vec![(17, MetadataValue::Int(2))]);
    let refused = mob_looks("pufferfish", &[], &look("puff_state", Tag::Int(3)));
    assert_eq!(refused, Err("puff_state".to_owned()));
}

#[test]
fn a_bat_hangs_and_takes_off() {
    let hung = mob_looks("bat", &[], &look("resting", Tag::Byte(1))).unwrap();
    assert_eq!(hung, vec![(16, MetadataValue::Byte(1))]);
    let off = mob_looks("bat", &hung, &look("resting", Tag::Byte(0))).unwrap();
    assert_eq!(off, vec![(16, MetadataValue::Byte(0))]);
}

#[test]
fn a_sniffer_takes_every_state_of_vanilla() {
    let states = [
        "idling",
        "feeling_happy",
        "scenting",
        "sniffing",
        "searching",
        "digging",
        "rising",
    ];
    // The mob shows none yet, so idling is told too.
    for (number, state) in states.into_iter().enumerate() {
        let shown = mob_looks("sniffer", &[], &look("state", name(state))).unwrap();
        let number = u8::try_from(number).unwrap();
        assert_eq!(shown, vec![(18, MetadataValue::SnifferState(number))]);
    }
}

#[test]
fn a_panda_rolls_while_it_sits_and_stops() {
    let sits = mob_looks("panda", &[], &look("sitting", Tag::Byte(1))).unwrap();
    assert_eq!(sits, vec![(23, MetadataValue::Byte(0x08))]);
    let rolls = mob_looks("panda", &sits, &look("rolling", Tag::Byte(1))).unwrap();
    assert_eq!(rolls, vec![(23, MetadataValue::Byte(0x0c))]);
    let stops = mob_looks("panda", &rolls, &look("rolling", Tag::Byte(0))).unwrap();
    assert_eq!(stops, sits);
}

#[test]
fn a_shulker_sits_on_a_side_and_peeks() {
    let mut looks = look("attach_face", name("east"));
    looks.insert("peek".to_owned(), Tag::Int(100));
    let open = mob_looks("shulker", &[], &looks).unwrap();
    assert_eq!(open.len(), 2);
    assert!(open.contains(&(16, MetadataValue::Direction(5))));
    assert!(open.contains(&(17, MetadataValue::Byte(100))));
    let refused = mob_looks("shulker", &[], &look("peek", Tag::Int(101)));
    assert_eq!(refused, Err("peek".to_owned()));
}
