use std::collections::BTreeMap;
use std::fs;

use super::*;
use crate::standards::counts::{Counts, read};

/// The lines of the refused waits in the body of a test, which starts at line 1.
fn refused(body: &str) -> Vec<usize> {
    functions::fixed_waits("a.rs", &format!("async fn a_test() {{ {body}\n}}")).unwrap()
}

#[test]
fn a_fixed_wait_before_an_assertion_is_refused() {
    let assertions = [
        "seen(&mut ann, 500).await;\nassert_eq!(ann.at(0), 1);",
        "ann.wait(500).await;\nassert_blocks(&ann, &want);",
        "tokio::time::sleep(LONG).await;\nassert!(file.exists());",
        "assert!(seen(&mut ann, 500).await.contains(&x));",
        "let [x] = ann.seen_for(LONG).await.unwrap()[..] else { panic!(\"none\") };",
        "match seen(&mut ann, 500).await[..] {\n[x] => x,\n_ => panic!(\"none\"),\n}",
        "let id = seen(&mut ann, 9).await.iter().find_map(id).unwrap();",
        "for x in all {\nseen(&mut ann, 500).await;\nassert!(ann.has(x));\n}",
    ];
    for body in assertions {
        assert_eq!(refused(body).len(), 1, "{body}");
    }
}

#[test]
fn what_a_wait_gave_is_followed_to_a_later_assertion() {
    let later = "let got = seen(&mut ann, 500).await;\nann.close().await;\n\
                 let first = got.first();\nbob.close().await;\n";
    assert_eq!(refused(&format!("{later}assert!(first.is_some());")), [1]);
    assert_eq!(refused(&format!("{later}first.unwrap();")), [1]);
    assert!(refused(&format!("{later}assert!(other);")).is_empty());
    // The name holds something else by then.
    let again = "let got = until(&mut ann, done).await;\nassert!(got.is_empty());";
    assert!(refused(&format!("{later}{again}")).is_empty());
}

#[test]
fn a_poll_and_a_wait_before_another_wait_pass() {
    let passing = [
        "for _ in 0..600 {\nif done() { break; }\nseen(&mut ann, 100).await;\n}\nassert!(done());",
        "while !done() {\nassert!(now() < end);\nann.wait(100).await;\n}\nassert!(done());",
        "seen(&mut ann, 500).await;\nann.until(done).await;\nassert!(done());",
        "seen(&mut ann, 500).await;\ninstance.shutdown().await;",
        "nothing_for(&mut ann, 500, wrong).await;\nassert!(done());",
        "if late {\nlet left = seen(&mut ann, 500).await;\npanic!(\"{left:?}\", left);\n}",
        "child.wait().unwrap();\nassert!(done());",
    ];
    for body in passing {
        assert!(refused(body).is_empty(), "{body}");
    }
}

#[test]
fn a_helper_of_the_file_that_ends_in_a_fixed_wait_is_one() {
    let helper = "async fn put(ann: &mut Player) {\nann.click().await;\nann.wait(400).await;\n}\n";
    let test = "async fn a_test() {\nput(&mut ann).await;\nassert!(ann.has());\n}\n";
    assert_eq!(
        functions::fixed_waits("a.rs", &format!("{helper}{test}")).unwrap(),
        [6],
        "the call, not the helper"
    );
    // A name of the file is not the one of the shared helpers.
    let own = "async fn others(c: &mut C, done: D) {\nc.until(done).await;\n}\n\
               async fn a_test() {\nothers(&mut ann, done).await;\nassert!(ann.has());\n}\n";
    assert!(functions::fixed_waits("a.rs", own).unwrap().is_empty());
}

#[test]
fn only_the_shared_window_helpers_may_assert_after_a_fixed_wait() {
    let helper = "async fn stays(c: &mut C) {\nc.wait(400).await;\nassert!(c.holds());\n}\n";
    let waits = |path: &str, text: &str| functions::fixed_waits(path, text).unwrap();
    let shared = "crates/orewyn/tests/it/common/worlds.rs";
    assert!(waits(shared, helper).is_empty());
    assert_eq!(waits("crates/orewyn/tests/it/chat.rs", helper), [2]);
    assert_eq!(waits(shared, &helper.replace("stays", "lasts")), [2]);
}

fn counts(all: &[(&str, usize)]) -> Counts {
    all.iter().map(|&(path, n)| (path.to_owned(), n)).collect()
}

#[test]
fn a_file_has_exactly_what_its_list_says() {
    let found = BTreeMap::from([
        ("a.rs".to_owned(), vec![3, 9]),
        ("b.rs".to_owned(), vec![4]),
        ("c.rs".to_owned(), vec![5]),
    ]);
    let mut problems = Vec::new();
    let listed = counts(&[("a.rs", 1), ("b.rs", 1), ("c.rs", 2), ("gone.rs", 1)]);
    RULE.compare(&found, &listed, &mut problems);
    assert_eq!(problems.len(), 3, "{problems:?}");
    assert!(problems[0].starts_with("a.rs: 2 fixed waits before an assertion, at the lines 3, 9"));
    assert!(problems[1].starts_with("c.rs: 1 fixed waits before an assertion are left"));
    assert!(problems[2].starts_with("gone.rs: 0 fixed waits before an assertion are left"));
}

#[test]
fn a_list_never_grows_but_a_moved_file_keeps_its_count() {
    let main = counts(&[("a.rs", 2), ("moved.rs", 3)]);
    let growths = |listed: &[(&str, usize)]| {
        let mut problems = Vec::new();
        RULE.grown(&main, &counts(listed), |p| p != "moved.rs", &mut problems);
        problems.len()
    };
    assert_eq!(growths(&[("a.rs", 1), ("new.rs", 3)]), 0);
    assert_eq!(growths(&[("a.rs", 3)]), 1);
    assert_eq!(growths(&[("new.rs", 4)]), 1);
    assert_eq!(growths(&[("new.rs", 2), ("newer.rs", 2)]), 1);
}

#[test]
fn a_line_that_is_no_entry_or_comes_twice_is_a_problem() {
    let mut problems = Vec::new();
    let mut listed = Counts::new();
    read(
        RULE.old,
        "x",
        "a.rs 2\nb.rs\nc.rs 0\na.rs 1\n",
        &mut listed,
        &mut problems,
    );
    assert_eq!(problems.len(), 3, "{problems:?}");
}

/// Two pull requests that merged at the same time leave main with a wait that no list has.
#[test]
fn a_wait_that_the_code_of_main_has_may_be_listed() {
    let repository = tempfile::tempdir().unwrap();
    let root = repository.path();
    let git = |args: &[&str]| {
        let done = crate::standards::git(root).args(args).output().unwrap();
        assert!(done.status.success(), "{done:?}");
    };
    let wait = "seen(&mut ann, 500).await;\nassert!(ann.has());\n";
    fs::write(root.join("a.rs"), format!("async fn a() {{\n{wait}}}")).unwrap();
    git(&["init", "-q"]);
    git(&["add", "."]);
    let who = ["-c", "user.name=a", "-c", "user.email=a@example.com"];
    git(&[&who[..], &["commit", "-q", "--no-verify", "-m", "a"]].concat());

    let listed = counts(&[("a.rs", 1), ("new.rs", 1)]);
    let main = RULE
        .with_code_of_main(root, "HEAD", counts(&[("b.rs", 2)]), &listed)
        .unwrap();
    assert_eq!(main, counts(&[("a.rs", 1), ("b.rs", 2)]));
    let mut problems = Vec::new();
    RULE.grown(&main, &listed, |_| true, &mut problems);
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert!(problems[0].starts_with("new.rs: "));
}
