use super::*;

#[test]
fn a_direct_call_is_found_by_its_line() {
    let text = "\
use std::time::Instant;
use tokio::time::{self, sleep};
fn a(at: Instant) {
    let _ = std::time::SystemTime::now();
    std::thread::sleep(at.elapsed());
    tokio::select! { () = sleep(PAUSE) => {} }
    let _ = map.unwrap_or_else(Instant::now);
}
";
    assert_eq!(calls::lines(text).unwrap(), [2, 4, 5, 5, 6, 7]);
}

#[test]
fn the_clock_other_sleeps_and_text_are_not_calls() {
    let text = r#"
/// Never `Instant::now()`.
fn sleep(clock: &dyn Clock) {
    let _ = clock.now();
    player.sleep(bed);
    bed::sleep(player);
    let _ = "thread::sleep";
    let _ = stats.elapsed(since);
}
"#;
    assert!(calls::lines(text).unwrap().is_empty());
}

#[test]
fn an_allow_entry_names_a_file_or_a_folder_and_gives_a_reason() {
    let mut problems = Vec::new();
    let entries = allowed("# c\na/b.rs the clock\nc/ benches\nd.rs\n", &mut problems);
    assert_eq!(entries, [("a/b.rs", "the clock"), ("c/", "benches")]);
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert!(covers("c/", "c/d/e.rs"));
    assert!(covers("a/b.rs", "a/b.rs"));
    assert!(!covers("a/b.rs", "a/b.rs.orig"));
}
