use std::collections::BTreeMap;

use crate::plugin::manifest::{CodeCommand, declare};
use crate::plugin::{ContractCatalog, Manifest, conflict_report, field_conflicts, resolve};

/// A line break and an escape sequence, as a TOML basic string writes them.
const BAD: &str = r"\n\u001b[2J";
const HEAD: &str = "id = \"test:a\"\nversion = \"1\"\n";

fn assert_escaped(message: &str) {
    let visible = |c: char| c == ' ' || c.is_ascii_graphic();
    assert!(message.chars().all(visible), "{message:?}");
    // A command's syntax is split at white space, so a message may hold no line break.
    assert!(message.contains("\\u{1b}[2J"), "{message:?}");
}

fn parse(rest: &str) -> Manifest {
    let text = format!("{HEAD}{rest}");
    Manifest::parse(&text).unwrap_or_else(|e| panic!("{e}"))
}

#[test]
fn a_manifest_refusal_escapes_each_string_that_the_manifest_chose() {
    let cases = [
        // An unknown key, and a value of the wrong type.
        "\"X\" = 1",
        "[permissions]\n\"X\" = 1",
        "[requires]\n\"X\" = \"no\"",
        "[optional]\n\"X\" = \"no\"",
        "[provides]\n\"X\" = \"no\"",
        "[requires]\n\"X\" = \"1\"\n[optional]\n\"X\" = \"1\"",
        "[files]\n\"X\" = \"\"",
        "cookies = [\"X\"]",
        "[components.\"X\"]\nsize = 4",
        "[components.\"test:X\"]\nsize = 0",
        "[queries.\"X\"]",
        "[queries.q]\nread = [\"host:X\"]",
        "[events.\"orewyn:X\"]",
        "[events.defines.\"X\"]",
        "[events.defines.\"test:e\"]\nstages = [\"X\"]",
        "[events.defines.\"test:e\".field.\"X\"]\ntype = \"flag\"",
        "[events.\"orewyn:player/command\"]\nsets = [\"X\"]",
        "[spawns.\"X\"]\ncategory = \"monster\"",
        "[spawns.zombie]\ncategory = \"X\"",
        "[permissions]\nrequest = [\"host:blocks/behaviour\"]\n[blocks]\n\"X\" = []",
        "[permissions]\ncluster-services = [\"X\"]",
        "[named-permissions]\n\"X\" = 0",
    ];
    for case in cases {
        let text = format!("{HEAD}{}", case.replace('X', BAD));
        let refused = Manifest::parse(&text).expect_err(case).to_string();
        assert_escaped(&refused);
    }
}

#[test]
fn a_command_refusal_escapes_each_string_of_the_declaration() {
    let cases = [
        r#""syntax":"X""#,
        r#""syntax":"warp <X:word>""#,
        r#""syntax":"warp","permission":"test:X""#,
        r#""syntax":"warp","suggests":["X"]"#,
        r#""syntax":"warp","X":1"#,
    ];
    for case in cases {
        let line = format!(r#"{{"plugin":"test:a",{}}}"#, case.replace('X', BAD));
        let refused = match serde_json::from_str::<CodeCommand>(&line) {
            Ok(command) => declare(&mut parse(""), &command)
                .expect_err(case)
                .to_string(),
            // As `manifests_from_wasm` tells a line that does not parse.
            Err(e) => crate::plugin::ManifestError::Wasm(e.to_string()).to_string(),
        };
        assert_escaped(&refused);
    }
}

struct Catalog(bool);

impl ContractCatalog for Catalog {
    fn exclusive(&self, _: &str) -> Option<bool> {
        self.0.then_some(false)
    }
}

#[test]
fn a_graph_refusal_escapes_contracts_components_and_blocks() {
    let requires = parse(&format!("[requires]\n\"c{BAD}\" = \"1\""));
    for known in [false, true] {
        let refused = resolve(
            std::slice::from_ref(&requires),
            &BTreeMap::new(),
            &Catalog(known),
        );
        assert_escaped(&refused.expect_err("unknown or missing").to_string());
    }
    let query = parse(&format!("[queries.q]\nread = [\"test:c{BAD}\"]"));
    let unknown = field_conflicts(&[&query]).expect_err("nobody defines it");
    assert_escaped(&unknown.to_string());
    let component = parse(&format!("[components.\"test:c{BAD}\"]\nsize = 4"));
    let twice = field_conflicts(&[&component, &component]).expect_err("two definers");
    assert_escaped(&twice.to_string());
}

#[test]
fn a_conflict_report_escapes_events_and_fields() {
    let definer = parse("[events.defines.\"test:e\"]");
    let subscriber = parse(&format!(
        "[events.\"other:e{BAD}\"]\nreact = true\n\
         [events.\"test:e\"]\nsets = [\"f{BAD}\"]"
    ));
    let report = conflict_report(&[&definer, &subscriber], &BTreeMap::new(), &[]);
    assert_eq!(report.errors.len(), 2);
    for problem in &report.errors {
        assert_escaped(&problem.to_string());
    }
}
