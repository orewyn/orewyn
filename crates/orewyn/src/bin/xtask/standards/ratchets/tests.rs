use super::*;
use crate::standards::sources::source;

fn found(files: &[(&str, &str)]) -> Ratchets {
    let sources: Vec<Source> = files.iter().map(|(p, t)| source(p, t)).collect();
    counts(&sources).expect("the files parse")
}

fn problems(found: &Ratchets, pins: &str) -> Vec<String> {
    let mut problems = Vec::new();
    compare(found, &parse(pins).expect("the pins parse"), &mut problems);
    problems
}

#[test]
fn only_code_counts_in_the_folder_of_its_crate() {
    let code = "// unsafe, #[allow(a)]\nconst A: &str = \"unsafe map_err(|_|\";\n\
                unsafe fn f() { unsafe {} }\n\
                #![allow(a, reason = \"b\")]\n#[cfg_attr(test, allow(c))]\n#[expect(d)]\n\
                fn g() { x.map_err(|_| E); x.map_err(|e| E(e)); x.map_err(move |_e| E); allow(1); }";
    let found = found(&[
        ("crates/a/src/lib.rs", code),
        ("crates/a/tests/it/main.rs", "unsafe fn t() {}"),
        ("test/fuzz/src/lib.rs", "fn f() { m!(y.map_err(|_| E)) }"),
        ("crates/a/src/generated/x.rs", "unsafe fn g() {}"),
    ]);
    let pins = "[unsafe]\n\"crates/a\" = 3\n[allow]\n\"crates/a\" = 2\n\
                [dropped-errors]\n\"crates/a\" = 1\n\"test/fuzz\" = 1\n[builtin-commands]\n";
    assert_eq!(problems(&found, pins), Vec::<String>::new());
}

#[test]
fn a_count_above_or_below_its_pin_fails() {
    let found = found(&[("crates/a/src/lib.rs", "unsafe fn f() {}")]);
    let pins = "[unsafe]\n\"crates/b\" = 2\n[allow]\n\"crates/a\" = 1\n[gone]\n";
    assert_eq!(
        problems(&found, pins),
        [
            "ratchets.toml: there is no ratchet [gone]: remove it",
            "ratchets.toml: [allow] \"crates/a\" has 0, below its pin of 1: remove its line",
            "ratchets.toml: add the table [builtin-commands]",
            "ratchets.toml: add the table [dropped-errors]",
            "ratchets.toml: [unsafe] \"crates/a\" has 1, above its pin of 0: remove the new ones",
            "ratchets.toml: [unsafe] \"crates/b\" has 0, below its pin of 2: remove its line",
        ]
    );
    let lower = "[unsafe]\n\"crates/a\" = 2\n[allow]\n[dropped-errors]\n[builtin-commands]\n";
    assert_eq!(
        problems(&found, lower),
        ["ratchets.toml: [unsafe] \"crates/a\" has 1, below its pin of 2: lower the pin to 1"]
    );
}

#[test]
fn pins_may_move_but_never_add_up_to_more() {
    let rose = |before: &str, after: &str| {
        let read = |text| parse(text).expect("the pins parse");
        rises(&read(before), &Ratchets::new(), &read(after))
    };
    let main = "[allow]\n\"crates/a\" = 3\n";
    let moved = "[allow]\n\"crates/a\" = 1\n\"crates/b\" = 2\n";
    assert_eq!(rose(main, moved), Vec::<String>::new());
    let new = "[allow]\n\"crates/a\" = 3\n[unsafe]\n\"crates/a\" = 9\n";
    assert_eq!(rose(main, new), Vec::<String>::new());
    assert_eq!(
        rose(main, "[allow]\n\"crates/a\" = 4\n"),
        ["ratchets.toml: the pins of [allow] add up to 4, and to 3 on main: a pin never rises"]
    );
    assert_eq!(rose("[allow]\n", main).len(), 1);
}

#[test]
fn pins_may_rise_to_what_the_code_of_main_has() {
    let dir = tempfile::tempdir().expect("a folder");
    let root = dir.path();
    let write = |path: &str, text: &str| {
        let path = root.join(path);
        fs::create_dir_all(path.parent().expect("a parent")).expect("a folder");
        fs::write(path, text).expect("a file");
    };
    let git = |args: &str| {
        let identity = ["-c", "user.name=t", "-c", "user.email=t@example.com"];
        let status = crate::standards::git(root)
            .args(identity)
            .args(args.split(' '))
            .status()
            .expect("git runs");
        assert!(status.success(), "git {args}");
    };
    let pins = |n: usize| {
        let folder = if n == 0 {
            String::new()
        } else {
            format!("\"crates/a\" = {n}\n")
        };
        write(
            FILE,
            &format!("[unsafe]\n{folder}[allow]\n[dropped-errors]\n[builtin-commands]\n"),
        );
    };
    let problems = |code: &str| {
        let mut problems = Vec::new();
        let sources = [source("crates/a/src/lib.rs", code)];
        write(&sources[0].path, code);
        check(root, &sources, &mut problems).expect("the check runs");
        problems
    };
    // Two merges side by side left main with a use that no pin names.
    let main = "unsafe fn f() {}";
    git("init -q");
    pins(0);
    write("crates/a/src/lib.rs", main);
    git("add -A");
    git("commit -q --no-verify -m main");
    git("update-ref refs/remotes/origin/main HEAD");

    pins(1);
    assert_eq!(problems(main), Vec::<String>::new());
    pins(2);
    assert_eq!(
        problems("unsafe fn f() {} unsafe fn g() {}"),
        ["ratchets.toml: the pins of [unsafe] add up to 2, and to 1 on main: a pin never rises"]
    );
}

#[test]
fn a_built_in_command_counts_in_tests_alone() {
    let lines = "const A: [&str; 3] = [\"give Ann stick\", \"version\", \"list of kits\"];\n\
                 fn t() { i.command(\"/time set day\"); i.command(&format!(\"list {x}\")); \
                 i.command(\"scene give Ann 1 stick\"); e.expect(\"test config\"); }";
    let found = found(&[
        ("crates/a/tests/it/main.rs", lines),
        ("crates/a/src/lib.rs", lines),
    ]);
    let pins = "[unsafe]\n[allow]\n[dropped-errors]\n[builtin-commands]\n\"crates/a\" = 3\n";
    assert_eq!(problems(&found, pins), Vec::<String>::new());
}
