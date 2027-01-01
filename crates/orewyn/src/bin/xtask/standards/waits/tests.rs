use super::*;
use crate::standards::sources::source;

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

#[test]
fn each_wait_in_the_tests_of_a_crate_is_a_problem() {
    let wait = "seen(&mut ann, 500).await;\nassert!(ann.has());\n";
    let text = format!("async fn a() {{\n{wait}{wait}}}");
    let files = [
        source("crates/a/tests/it/chat.rs", &text),
        source("crates/a/src/lib.rs", &text),
    ];
    let mut problems = Vec::new();
    check(&files, &mut problems).unwrap();
    assert_eq!(problems.len(), 1, "{problems:?}");
    let start = "crates/a/tests/it/chat.rs: 2 fixed waits before an assertion, at the lines 2, 4: ";
    assert!(problems[0].starts_with(start), "{problems:?}");
}
