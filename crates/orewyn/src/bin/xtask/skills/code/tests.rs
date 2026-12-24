use std::path::Path;

use super::{Out, compile, write_project};

/// Two checks share one target folder. A build of one folder that ends after the other
/// wrote its sources must not make the other count as fresh.
#[test]
fn a_build_of_another_work_folder_does_not_hide_an_error() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let bad = root.join("target/skills-check-race-bad");
    let good = root.join("target/skills-check-race-good");
    let src = Out {
        source: "use orewyn::no_such_thing;\n".to_owned(),
        origins: vec![(String::new(), String::new(), 1)],
    };
    write_project(&root, &bad, &src.source).unwrap_or_else(|e| panic!("{e}"));
    let mut problems = Vec::new();
    compile(&root, &good, &Out::default(), &mut problems).unwrap_or_else(|e| panic!("{e}"));
    assert!(problems.is_empty(), "{problems:?}");
    // What `compile` does after `write_project`, without writing the sources again.
    super::cargo_check(&root, &bad, &src, &mut problems).unwrap_or_else(|e| panic!("{e}"));
    assert!(!problems.is_empty());
}
