#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use alloc::string::String;

use proptest::prelude::*;

use super::{ParseError, parse, write};
use crate::{MAX_DEPTH, Nbt};

/// `levels` compounds and lists, one inside the other.
fn nested(levels: usize) -> String {
    let inner = levels - 1;
    format!("{{a:{}{}}}", "[".repeat(inner), "]".repeat(inner))
}

#[test]
fn a_compound_keeps_spaces_in_strings_and_round_trips() {
    let text = r#"{CustomName:"My chest", Items:[{Slot:0b,id:"minecraft:stick",count:3}]}"#;
    let read = parse(text).unwrap();
    assert_eq!(
        read.get("CustomName"),
        Some(&Nbt::String("My chest".into()))
    );
    assert_eq!(parse(&write(&Nbt::Compound(read.clone()))), Ok(read));
}

#[test]
fn nesting_stops_at_vanillas_depth() {
    assert!(parse(&nested(MAX_DEPTH)).is_ok());
    assert_eq!(parse(&nested(MAX_DEPTH + 1)), Err(ParseError::TooDeep));
    assert_eq!(parse(&"{a:".repeat(100_000)), Err(ParseError::TooDeep));
}

#[test]
fn text_that_is_no_compound_names_the_place() {
    assert_eq!(parse("{a:}"), Err(ParseError::Syntax(3)));
    assert!(parse("[1]").is_err());
    assert!(parse("{a:1}x").is_err());
}

proptest! {
    #[test]
    fn any_text_is_read_without_a_panic(text in r#"[\{\}\[\]:;,"'\\ a-zBIL0-9.]{0,200}"#) {
        let _ = parse(&text);
    }
}
