use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::time::Duration;

use anyhow::Result;

use super::{Driver, follow, settle};

/// A client whose agent answers `chunks` with each of `chunks` in turn, then with the last.
/// Returns the driver and the thread, which yields the commands it was sent.
fn agent(chunks: &'static [&str]) -> Result<(Driver, std::thread::JoinHandle<Vec<String>>)> {
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let stream = TcpStream::connect(listener.local_addr()?)?;
    let thread = std::thread::spawn(move || {
        let mut heard = Vec::new();
        let mut answers = chunks.iter();
        let mut last = "";
        let Ok(mut writer) = stream.try_clone() else {
            return heard;
        };
        for line in BufReader::new(stream).lines().map_while(Result::ok) {
            if line == "chunks" {
                last = answers.next().copied().unwrap_or(last);
                let _ = writeln!(writer, "ok {last}");
            } else {
                let _ = writeln!(writer, "ok");
            }
            heard.push(line);
        }
        heard
    });
    let driver = Driver::accept(&listener, Duration::from_secs(5))?;
    Ok((driver, thread))
}

#[test]
#[allow(
    clippy::panic_in_result_fn,
    reason = "a failed assertion fails the test"
)]
fn each_path_gets_a_screenshot_after_the_chunks_settle() -> Result<()> {
    let (mut driver, thread) = agent(&["3 false", "9 false", "9 true"])?;
    let mut answers = Vec::new();
    let b = std::env::temp_dir().join("orewyn-screenshot-test/b.png");
    let requests = format!("a.png\n\n{}\n", b.display());
    follow(&mut driver, requests.as_bytes(), &mut answers)?;
    drop(driver);
    let heard = thread.join().unwrap_or_default();

    let a = std::env::current_dir()?.join("a.png");
    assert_eq!(
        String::from_utf8(answers)?,
        format!("joined\nsaved {}\nsaved {}\n", a.display(), b.display())
    );
    let first = heard.iter().position(|l| l.starts_with("screenshot"));
    assert!(first.is_some_and(|at| at >= 3), "{heard:?}");
    assert_eq!(heard.last(), Some(&format!("screenshot {}", b.display())));
    Ok(())
}

#[test]
#[allow(
    clippy::panic_in_result_fn,
    reason = "a failed assertion fails the test"
)]
fn chunks_that_are_never_built_fail() -> Result<()> {
    let (mut driver, _thread) = agent(&["9 false"])?;
    let error = settle(
        &mut driver,
        Duration::from_millis(20),
        Duration::from_millis(100),
    );
    assert!(error.is_err_and(|e| e.to_string().contains("9 false")));
    Ok(())
}
