//! Rotation, pruning and going on with a file.

use time::Month;

use super::*;

fn names(dir: &Path) -> Vec<String> {
    let mut all: Vec<String> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .collect();
    all.sort_unstable();
    all
}

fn day(d: u8) -> Date {
    Date::from_calendar_date(2030, Month::March, d).unwrap_or(Date::MIN)
}

#[test]
fn a_new_day_and_a_full_file_rotate_and_the_oldest_files_go() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    std::fs::write(dir.path().join("events.jsonl"), "kept")?;
    std::fs::write(dir.path().join("2000-01-01-01.log"), "not ours")?;
    let files = LogFiles::open(dir.path(), 10, 2)?;
    let mut state = files.0.lock().unwrap_or_else(PoisonError::into_inner);
    state.append(day(1), b"one\n")?;
    state.append(day(1), b"two\n")?;
    // Over 10 bytes.
    state.append(day(1), b"three\n")?;
    state.append(day(2), b"four\n")?;
    state.append(day(3), b"five\n")?;
    assert_eq!(
        names(dir.path()),
        [
            "2000-01-01-01.log",
            "2030-03-01-2.log",
            "2030-03-02-1.log",
            "events.jsonl",
            "latest.log"
        ]
    );
    assert_eq!(
        std::fs::read_to_string(dir.path().join("latest.log"))?,
        "five\n"
    );
    Ok(())
}

#[test]
fn a_file_that_someone_removed_starts_again() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let mut files = LogFiles::open(dir.path(), 10, 2)?;
    files.write_all(b"first\n")?;
    std::fs::remove_file(dir.path().join("latest.log"))?;
    files.write_all(b"second\n")?;
    assert_eq!(
        std::fs::read_to_string(dir.path().join("latest.log"))?,
        "second\n"
    );
    assert_eq!(names(dir.path()), ["latest.log"]);
    Ok(())
}

#[test]
fn a_later_run_goes_on_with_the_file() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    LogFiles::open(dir.path(), 100, 2)?.write_all(b"first\n")?;
    LogFiles::open(dir.path(), 100, 2)?.write_all(b"second\n")?;
    assert_eq!(
        std::fs::read_to_string(dir.path().join("latest.log"))?,
        "first\nsecond\n"
    );
    Ok(())
}
