use super::*;

pub(in crate::standards) fn source(path: &str, text: &str) -> Source {
    Source {
        path: path.to_owned(),
        text: text.to_owned(),
    }
}

fn shipped(sources: &[Source]) -> Vec<(&str, usize)> {
    outside(sources)
        .iter()
        .flat_map(|f| f.lines.iter().map(|(n, _)| (f.source.path.as_str(), *n)))
        .collect()
}

#[test]
fn what_stands_under_cfg_test_is_left_out() {
    let lib = source(
        "a/src/lib.rs",
        "fn a() {}\n#[cfg(test)]\nfn b(\n    c: u8,\n) {\n}\nfn d() {}\n#[cfg(test)]\nuse e;\nfn f() {}",
    );
    assert_eq!(
        shipped(&[lib]),
        [
            ("a/src/lib.rs", 1),
            ("a/src/lib.rs", 7),
            ("a/src/lib.rs", 10)
        ]
    );
}

#[test]
fn a_file_is_a_test_by_its_declaration_not_by_the_end_of_its_name() {
    let sources = [
        source("a/src/game_tests.rs", "fn a() {}"),
        source(
            "a/src/lib.rs",
            "#[cfg(test)]\nmod support;\n#[cfg(test)]\n#[path = \"lib_tests.rs\"]\nmod other;",
        ),
        source("a/src/support/deep.rs", "fn b() {}"),
        source("a/src/lib_tests.rs", "fn c() {}"),
        source("a/tests/it/main.rs", "fn d() {}"),
    ];
    assert_eq!(shipped(&sources), [("a/src/game_tests.rs", 1)]);
}
