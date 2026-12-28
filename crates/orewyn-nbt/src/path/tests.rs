#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use alloc::string::String;
use alloc::vec::Vec;

use proptest::prelude::*;

use super::NbtPath;
use crate::snbt::{parse, write};
use crate::{MAX_DEPTH, Nbt, NbtCompound, NbtList};

fn nbt(text: &str) -> NbtCompound {
    parse(text).unwrap()
}

fn tag(text: &str) -> Nbt {
    nbt(&format!("{{v:{text}}}")).get("v").unwrap().clone()
}

fn path(text: &str) -> NbtPath {
    NbtPath::parse(text).unwrap()
}

const DATA: &str =
    r#"{a:{b:1},"a b":{c:2},x:3,list:[{k:1,n:1},{k:2},{k:1,t:[1,2]}],arr:[I;5,6,7]}"#;

#[test]
fn get_selects_as_vanilla() {
    let data = nbt(DATA);
    for (text, found_text) in [
        ("a.b", "[1]"),
        (r#""a b".c"#, "[2]"),
        ("'x'", "[3]"),
        ("list[0].k", "[1]"),
        ("list[-1].k", "[1]"),
        ("list[].k", "[1,2,1]"),
        ("list[{k:1}].k", "[1,1]"),
        ("list[{t:[2]}].k", "[1]"),
        ("a{b:1}.b", "[1]"),
        ("{x:3}.x", "[3]"),
        ("arr[-1]", "[7]"),
        ("arr[]", "[5,6,7]"),
        ("a{b:2}", "[]"),
        ("{x:4}.x", "[]"),
        ("list[3]", "[]"),
        ("list[-4]", "[]"),
        ("list[{t:[]}]", "[]"),
    ] {
        let found = NbtList::new(path(text).get(&data)).map(Nbt::List);
        assert_eq!(found, Ok(tag(found_text)), "{text}");
    }
    assert_eq!(path("").get(&data), [Nbt::Compound(data.clone())]);
}

#[test]
fn text_that_is_no_path_is_refused() {
    for text in [
        ".", ".a", "a.", "a..b", "a b", "a[", "a[x]", "a[0]b", "a.{b:1}", "\"\"", "\"a", "a]",
        "a{b:}",
    ] {
        assert!(NbtPath::parse(text).is_err(), "{text}");
    }
    assert!(NbtPath::parse("a.".repeat(MAX_DEPTH).trim_end_matches('.')).is_ok());
    assert!(NbtPath::parse(&"a.".repeat(MAX_DEPTH + 1)).is_err());
}

#[test]
fn set_creates_parents_and_counts_changes() {
    for (before, at, value, after, count) in [
        ("{}", "a.b.c", "1", "{a:{b:{c:1}}}", 1),
        ("{a:1}", "a", "1", "{a:1}", 0),
        ("{}", "a[{k:1}].v", "2", "{a:[{k:1,v:2}]}", 1),
        ("{}", "a{k:1}.v", "2", "{a:{k:1,v:2}}", 1),
        ("{a:[]}", "a[]", "2", "{a:[2]}", 1),
        ("{a:[1,2]}", "a[]", r#""s""#, r#"{a:["s","s"]}"#, 2),
        ("{a:[1,2]}", "a[-1]", "9", "{a:[1,9]}", 1),
        ("{a:[1]}", "a[5]", "9", "{a:[1]}", 0),
        ("{a:[I;1,2]}", "a[0]", "9b", "{a:[I;9,2]}", 1),
        (
            "{a:[{k:1},{k:2}]}",
            "a[{k:2}]",
            "{k:3}",
            "{a:[{k:1},{k:3}]}",
            1,
        ),
        ("{a:1}", "", "{b:1}", "{b:1}", 1),
    ] {
        let mut data = nbt(before);
        assert_eq!(path(at).set(&mut data, &tag(value)), Ok(count), "{at}");
        assert_eq!(data, nbt(after), "{at}");
    }
}

#[test]
fn a_failed_set_leaves_the_data_alone() {
    for (before, at, value) in [
        ("{a:[1,2]}", "a[0]", r#""s""#),
        ("{a:[I;1]}", "a[0]", r#""s""#),
        ("{a:1}", "a.b", "1"),
        ("{a:1}", "a.b.c", "1"),
        ("{}", "a[0].b", "1"),
        ("{}", "", "1"),
    ] {
        let mut data = nbt(before);
        assert!(path(at).set(&mut data, &tag(value)).is_err(), "{at}");
        assert_eq!(data, nbt(before), "{at}");
    }
}

#[test]
fn merge_is_deep_and_refuses_other_tags() {
    let value = nbt("{b:{d:2}}");
    let mut data = nbt("{a:{b:{c:1}}}");
    assert_eq!(path("a").merge(&mut data, &value), Ok(1));
    assert_eq!(data, nbt("{a:{b:{c:1,d:2}}}"));
    assert_eq!(path("a").merge(&mut data, &value), Ok(0));
    assert_eq!(path("x.y").merge(&mut data, &value), Ok(1));
    assert_eq!(path("x.y").get(&data), [Nbt::Compound(value.clone())]);
    assert_eq!(path("l[]").merge(&mut data, &value), Ok(1));
    assert_eq!(path("l[0]").get(&data), [Nbt::Compound(value.clone())]);
    assert_eq!(path("").merge(&mut data, &nbt("{z:1}")), Ok(1));
    let mut data = nbt("{a:1,i:[I;1]}");
    assert!(path("a").merge(&mut data, &value).is_err());
    assert!(path("i[0]").merge(&mut data, &value).is_err());
    assert_eq!(data, nbt("{a:1,i:[I;1]}"));
}

#[test]
fn remove_counts_what_it_takes() {
    for (at, count, left) in [
        ("x", 1, "x"),
        ("list[{k:1}]", 2, "list[1]"),
        ("list[]", 3, "list[]"),
        ("list[-1].t[0]", 1, "list[2].t[1]"),
        ("arr[1]", 1, "arr[2]"),
        ("a{b:2}", 0, "a{b:2}"),
        ("", 0, "missing"),
    ] {
        let mut data = nbt(DATA);
        assert_eq!(path(at).remove(&mut data), count, "{at}");
        assert!(path(left).get(&data).is_empty(), "{at}");
    }
}

proptest! {
    #[test]
    fn any_text_is_used_without_a_panic(text in r#"[\{\}\[\]:;,."'\\ a-zBIL0-9-]{0,60}"#) {
        if let Ok(path) = NbtPath::parse(&text) {
            let mut data = nbt(DATA);
            let _ = path.get(&data);
            let _ = path.set(&mut data, &Nbt::Int(1));
            let _ = path.merge(&mut data, &NbtCompound::new());
            path.remove(&mut data);
        }
    }
}

fn found(path: &str) -> Vec<String> {
    let root =
        parse(r#"{Health:20.0f,"a b":1,Items:[{Slot:0b,id:"x"},{Slot:1b,id:"y"}],Pos:[I;1,2,3]}"#);
    let found = NbtPath::parse(path).unwrap().get(&root.unwrap());
    found.iter().map(write).collect()
}

#[test]
fn a_path_leads_to_what_it_names() {
    assert_eq!(found("Health"), ["20.0f"]);
    assert_eq!(found("\"a b\""), ["1"]);
    assert_eq!(found("Items[].id"), ["\"x\"", "\"y\""]);
    assert_eq!(found("Items[-1].id"), ["\"y\""]);
    assert_eq!(found("Items[{Slot:1b}].id"), ["\"y\""]);
    assert_eq!(found("Pos[0]"), ["1"]);
    assert_eq!(found("{Health:20.0f}.Pos[2]"), ["3"]);
    assert!(found("{Health:1.0f}").is_empty());
    assert!(found("Items[2]").is_empty());
    assert!(found("Missing.deeper").is_empty());
}

#[test]
fn insert_counts_from_both_ends_and_keeps_the_type_of_a_list() {
    let mut data = nbt("{l:[1,3],a:[B;1b],x:1}");
    let mut insert = |at: &str, index, value: &str| {
        let done = path(at).insert(&mut data, index, &tag(value));
        (done.map_err(|e| e.code()), format!("{data:?}"))
    };
    assert_eq!(insert("l", 1, "2").0, Ok(1));
    assert_eq!(insert("l", -1, "4").0, Ok(1));
    // A list takes no other type, and vanilla changes nothing then.
    assert_eq!(insert("l", 0, "'no'").0, Ok(0));
    assert_eq!(insert("a", -2, "7").0, Ok(1));
    assert_eq!(insert("new", 0, "5").0, Ok(1));
    assert_eq!(insert("l", 6, "9").0, Err(5));
    assert_eq!(insert("x", 0, "9").0, Err(3));
    let (_, after) = insert("l", -6, "0");
    assert_eq!(
        data,
        nbt("{l:[1,2,3,4],a:[B;7b,1b],x:1,new:[5]}"),
        "{after}"
    );
}
