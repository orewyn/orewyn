use orewyn_shared::world::config::{ConfigNode, ConfigValue};
use orewyn_shared::world::db::{decode, encode};

use super::tree;

/// Why `text` is refused. It never says the value.
fn refused(text: &str) -> String {
    let why = tree(text).unwrap_err();
    assert!(!why.contains("hunter22"), "{why}");
    why
}

fn read(text: &str) -> ConfigNode {
    let got = tree(text);
    let Ok(got) = got else {
        panic!("{text:?}: {got:?}")
    };
    got
}

#[test]
fn plain_words_are_read_by_the_core_schema_and_the_rest_is_text() {
    let got = read(concat!(
        "---\n",
        "a: TRUE\nb: -12\nc: 0o17\nd: 1.5e1\ne: .5\nf: -.inf\ng: 0\n",
        "h: 2026-12-29\ni: '12:30'\nj: 12:30\nk: 1_000\nl: \"off\"\nm: 'null'\nn: |\n  010\n",
        "o: ~\np: null\nq:\nr: [~, x]\n1: one\non: yes-man\n\"<<\": x\ns: <<\n",
    ));
    let value = |key| got.get(key).map(|n| n.value.clone());
    let text = |s: &str| Some(ConfigValue::Text(s.to_owned()));
    assert_eq!(value("a"), Some(ConfigValue::Bool(true)));
    assert_eq!(value("b"), Some(ConfigValue::Integer(-12)));
    assert_eq!(value("c"), Some(ConfigValue::Integer(15)));
    assert_eq!(value("d"), Some(ConfigValue::Float(15.0)));
    assert_eq!(value("e"), Some(ConfigValue::Float(0.5)));
    assert_eq!(value("f"), Some(ConfigValue::Float(f64::NEG_INFINITY)));
    assert_eq!(value("g"), Some(ConfigValue::Integer(0)));
    for (key, want) in [
        ("h", "2026-12-29"),
        ("i", "12:30"),
        ("j", "12:30"),
        ("k", "1_000"),
        ("l", "off"),
        ("m", "null"),
        ("n", "010\n"),
        ("1", "one"),
        ("on", "yes-man"),
        ("<<", "x"),
        ("s", "<<"),
    ] {
        assert_eq!(value(key), text(want), "{key}");
    }
    assert!(["o", "p", "q"].into_iter().all(|k| value(k).is_none()));
    assert_eq!(got.get("r").map(|r| r.items().len()), Some(1));
}

#[test]
fn a_file_with_nothing_in_it_is_an_empty_table() {
    for text in ["", "\u{feff}", "# only a comment\n", "---\n", "{}"] {
        assert_eq!(read(text).entries().len(), 0, "{text:?}");
    }
    for text in ["null", "~", "hunter22", "- hunter22", "[1]", "''"] {
        assert_eq!(
            refused(text),
            "line 1, column 1: the file is not a table",
            "{text:?}"
        );
    }
}

#[test]
fn what_the_settings_do_not_take_is_refused_by_line() {
    let second = "a: 1\nb: ";
    for (value, why) in [
        ("&x hunter22", "anchors"),
        ("*hunter22", "anchor"),
        ("!!str hunter22", "tags"),
        ("! hunter22", "tags"),
        ("!mine [hunter22]", "tags"),
        ("yes", "true or false"),
        ("Off", "true or false"),
        ("[ON]", "true or false"),
        ("010", "zero"),
        ("-007", "zero"),
        ("9223372036854775808", "does not fit"),
        ("0x8000000000000000", "does not fit"),
        ("1e999", "does not fit"),
        ("{<<: x}", "merge"),
        ("{k: 1, \"k\": hunter22}", "twice"),
        ("{[a]: 1}", "list or a table"),
        ("{'': hunter22}", "empty"),
    ] {
        let got = refused(&format!("{second}{value}\n"));
        assert!(got.starts_with("line 2, column "), "{value}: {got}");
        assert!(got.contains(why), "{value}: {got}");
    }
    assert_eq!(
        refused("a: 1\na: hunter22\n"),
        "line 2, column 1: a key is there twice"
    );
    assert!(refused("a: 1\n---\nb: hunter22\n").starts_with("line 2, column 1: a second"));
    assert!(refused("a: 1\n<<: {b: 2}\n").starts_with("line 2"));
}

/// The parser gives this error without end; the reader stops at the first.
#[test]
fn a_syntax_error_gives_line_column_and_reason_and_no_text_of_the_file() {
    let why = refused("a: 1\npassword: hunter22: c\n");
    assert!(why.starts_with("line 2, column "), "{why}");
    for text in [
        "a: [hunter22",
        "a: 'hunter22",
        "a: \"\\q hunter22\"",
        "\ta: @",
    ] {
        assert!(refused(text).starts_with("line "), "{text:?}");
    }
}

#[test]
fn nesting_and_expansion_are_bounded() {
    let flow = |n: usize| format!("a: {}{}", "[".repeat(n), "]".repeat(n));
    let block = |n: usize| format!("a:\n  {}x", "- ".repeat(n));
    // A list at the indentation of its key is one the parser does not count.
    let keys = |n: usize| {
        (0..n).fold(String::new(), |mut text, i| {
            let indent = "  ".repeat(i);
            for line in ["k:\n", "- \n"] {
                text.extend([indent.as_str(), line]);
            }
            text
        })
    };
    for deep in [flow, block] {
        let tree = read(&deep(99));
        // A plugin gets the tree in this form.
        assert_eq!(decode::<ConfigNode>(&encode(&tree)), Some(tree));
        assert!(refused(&deep(100)).contains("too deeply"));
        assert!(refused(&deep(100_000)).contains("too deeply"));
    }
    assert!(tree(&keys(200)).is_err());
    let mut laughs = "a: &a [x, x, x, x, x, x, x, x, x]\n".to_owned();
    for (of, name) in [("a", "b"), ("b", "c"), ("c", "d"), ("d", "e")] {
        let items = format!("*{of}, ").repeat(9);
        laughs.extend([name, ": &", name, " [", &items, "]\n"]);
    }
    assert!(refused(&laughs).starts_with("line 1, column "));
}
