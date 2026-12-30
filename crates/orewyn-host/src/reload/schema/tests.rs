use crate::plugin::Manifest;

use super::{defined, readers};

/// A component name and a query name with a line break and an escape sequence.
const COMPONENT: &str = r#""test:c\n\u001b[2J""#;

fn parse(rest: &str) -> Manifest {
    let text = format!("id = \"test:a\"\nversion = \"1\"\n{rest}");
    Manifest::parse(&text).unwrap_or_else(|e| panic!("{e}"))
}

fn component(version: u32) -> Manifest {
    parse(&format!(
        "[components.{COMPONENT}]\nsize = 4\nversion = {version}"
    ))
}

fn assert_escaped(why: &str) {
    assert!(why.contains("test:c\\n\\u{1b}[2J"), "{why:?}");
    assert!(!why.chars().any(char::is_control), "{why:?}");
}

#[test]
fn a_reload_refusal_escapes_a_component_name() {
    for (new, old) in [(parse(""), component(1)), (component(1), component(2))] {
        let why = defined(&new, &old).expect_err("refused");
        assert_escaped(&why);
    }
}

#[test]
fn a_reload_refusal_escapes_the_names_of_a_reader() {
    let query = format!("[queries.\"q\\r\"]\nread = [{COMPONENT}]");
    let reader = parse(&query);
    let why = readers(&[component(1).into()], &[&reader]).expect_err("refused");
    assert_escaped(&why);
    assert!(why.contains("q\\r"), "{why:?}");
}
