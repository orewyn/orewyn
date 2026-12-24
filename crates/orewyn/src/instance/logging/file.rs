//! `latest.log` and the rotated files beside it.
//!
//! `ponytail:` a line is written on the thread that logs it, as to standard
//! output. A disk that stalls stalls that thread. Upgrade path: a writer
//! thread behind a bounded queue.

use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use time::{Date, OffsetDateTime};
use tracing_subscriber::fmt::MakeWriter;

const LATEST: &str = "latest.log";

/// The log files of one directory.
#[derive(Debug, Clone)]
pub(super) struct LogFiles(Arc<Mutex<State>>);

#[derive(Debug)]
struct State {
    dir: PathBuf,
    max_size: u64,
    max_files: usize,
    /// `None` after a file could not be opened; the next line tries again.
    file: Option<File>,
    size: u64,
    /// The day of the first line of the file.
    day: Date,
    /// A failure is reported once, not for each line.
    failed: bool,
}

impl LogFiles {
    /// Goes on with the `latest.log` of an earlier run, if there is one.
    pub(super) fn open(dir: &Path, max_size: u64, max_files: usize) -> io::Result<Self> {
        std::fs::create_dir_all(dir)?;
        let file = append_to(&dir.join(LATEST))?;
        let meta = file.metadata()?;
        let day = match meta.modified() {
            Ok(at) if meta.len() > 0 => OffsetDateTime::from(at).date(),
            _ => today(),
        };
        Ok(Self(Arc::new(Mutex::new(State {
            dir: dir.to_owned(),
            max_size,
            max_files,
            file: Some(file),
            size: meta.len(),
            day,
            failed: false,
        }))))
    }
}

fn today() -> Date {
    OffsetDateTime::now_utc().date()
}

fn append_to(path: &Path) -> io::Result<File> {
    OpenOptions::new().create(true).append(true).open(path)
}

impl State {
    fn append(&mut self, day: Date, line: &[u8]) -> io::Result<()> {
        let length = line.len() as u64;
        if self.size > 0 && (day != self.day || self.size + length > self.max_size) {
            self.rotate()?;
        }
        if self.size == 0 {
            self.day = day;
        }
        let file = match &mut self.file {
            Some(file) => file,
            None => self.file.insert(append_to(&self.dir.join(LATEST))?),
        };
        file.write_all(line)?;
        self.size += length;
        Ok(())
    }

    /// Renames `latest.log` for its day and deletes what is over `max_files`.
    fn rotate(&mut self) -> io::Result<()> {
        let day = self.day.to_string();
        let mut old = rotated(&self.dir)?;
        let number = old
            .iter()
            .filter(|(d, _)| *d == day)
            .map(|(_, n)| *n)
            .max()
            .map_or(1, |n| n.saturating_add(1));
        // The file is closed before the rename, which Windows needs.
        self.file = None;
        match std::fs::rename(self.dir.join(LATEST), self.dir.join(name(&day, number))) {
            Ok(()) => old.push((day, number)),
            // Someone else moved or deleted it: a new file starts.
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(e),
        }
        self.size = 0;
        old.sort_unstable();
        let extra = old.len().saturating_sub(self.max_files);
        for (day, number) in old.iter().take(extra) {
            std::fs::remove_file(self.dir.join(name(day, *number)))?;
        }
        Ok(())
    }
}

fn name(day: &str, number: u32) -> String {
    format!("{day}-{number}.log")
}

/// The day and number of each rotated file. Other files, such as those of the
/// event inspector, are left alone.
fn rotated(dir: &Path) -> io::Result<Vec<(String, u32)>> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(dir)? {
        let file = entry?.file_name();
        let Some((day, number)) = file
            .to_str()
            .and_then(|f| f.strip_suffix(".log"))
            .and_then(|f| f.rsplit_once('-'))
        else {
            continue;
        };
        let is_day = day.len() == 10
            && day.bytes().enumerate().all(|(i, b)| match i {
                4 | 7 => b == b'-',
                _ => b.is_ascii_digit(),
            });
        if let (true, Ok(number)) = (is_day, number.parse::<u32>()) {
            // Only the name that `name` gives: `-01` is someone else's file.
            if file.to_str() == Some(name(day, number).as_str()) {
                found.push((day.to_owned(), number));
            }
        }
    }
    Ok(found)
}

impl<'a> MakeWriter<'a> for LogFiles {
    type Writer = Self;

    fn make_writer(&'a self) -> Self {
        self.clone()
    }
}

impl Write for LogFiles {
    /// Never fails: the console has the line, and the instance runs on.
    #[allow(
        clippy::print_stderr,
        reason = "the log itself cannot say that it failed"
    )]
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let mut state = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        match state.append(today(), buf) {
            Ok(()) => state.failed = false,
            Err(e) if !state.failed => {
                state.failed = true;
                eprintln!("cannot write the log file: {e}");
            }
            Err(_) => {}
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
#[allow(clippy::panic_in_result_fn, reason = "a test asserts")]
mod tests {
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
}
