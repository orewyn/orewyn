//! The console, typed at through a pseudo-terminal as a person would.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "tests fail loudly"
)]

use crate::common;
use crate::common::worlds::join;

/// Completion through the library: what Tab offers.
#[tokio::test]
async fn the_console_is_offered_only_what_it_can_run() {
    let instance = common::start("online-mode = false\n").await;
    let (player, _) = join(&instance, "Cleo").await;
    let completer = instance.completer();
    let names = completer.complete("gamem").await.unwrap();
    assert_eq!(names.items, ["gamemode"]);
    let who = completer.complete("/kick ").await.unwrap();
    assert_eq!(who.items, ["@a", "Cleo"], "@s and @p name the sender");
    drop(player);
    instance.shutdown().await;
}

#[cfg(unix)]
mod terminal {
    use std::fs::{File, OpenOptions};
    use std::io::{Read as _, Write as _};
    use std::path::Path;
    use std::process::Stdio;
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use rustix::pty::{OpenptFlags, grantpt, openpt, ptsname, unlockpt};
    use rustix::termios::{LocalModes, tcgetattr};

    /// The person's side of a pseudo-terminal.
    struct Screen {
        keys: File,
        /// The other side, held open to read its modes after the instance.
        tty: File,
        shown: Arc<Mutex<Vec<u8>>>,
        /// How much of `shown` an earlier wait has passed.
        seen: usize,
    }

    impl Screen {
        fn open() -> Self {
            let flags = OpenptFlags::RDWR | OpenptFlags::NOCTTY;
            let master = openpt(flags).unwrap();
            grantpt(&master).unwrap();
            unlockpt(&master).unwrap();
            let name = ptsname(&master, Vec::new()).unwrap();
            let tty = OpenOptions::new()
                .read(true)
                .write(true)
                .open(name.to_str().unwrap())
                .unwrap();
            let keys = File::from(master);
            let mut reads = keys.try_clone().unwrap();
            let shown = Arc::new(Mutex::new(Vec::new()));
            let into = Arc::clone(&shown);
            std::thread::spawn(move || {
                let mut buf = [0; 4096];
                while let Ok(n @ 1..) = reads.read(&mut buf) {
                    into.lock().unwrap().extend_from_slice(&buf[..n]);
                }
            });
            Self {
                keys,
                tty,
                shown,
                seen: 0,
            }
        }

        fn side(&self) -> Stdio {
            self.tty.try_clone().unwrap().into()
        }

        fn press(&mut self, keys: &str) {
            self.keys.write_all(keys.as_bytes()).unwrap();
        }

        /// Waits until `text` shows, after what earlier waits matched.
        async fn shows(&mut self, text: &str) {
            let wait = async {
                loop {
                    let all = String::from_utf8_lossy(&self.shown.lock().unwrap()).into_owned();
                    if let Some(at) = all.get(self.seen..).and_then(|new| new.find(text)) {
                        self.seen += at + text.len();
                        return;
                    }
                    tokio::time::sleep(Duration::from_millis(10)).await;
                }
            };
            if tokio::time::timeout(Duration::from_mins(1), wait)
                .await
                .is_err()
            {
                let all = String::from_utf8_lossy(&self.shown.lock().unwrap()).into_owned();
                panic!("{text:?} did not show in {all:?}");
            }
        }

        /// Whether a typed line is edited and echoed by the terminal again.
        fn is_as_before(&self) -> bool {
            let modes = tcgetattr(&self.tty).unwrap().local_modes;
            modes.contains(LocalModes::ICANON | LocalModes::ECHO)
        }
    }

    fn instance(dir: &Path, screen: &Screen) -> tokio::process::Child {
        let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla");
        let config = dir.join("orewyn.toml");
        let text = format!(
            "bind = \"127.0.0.1\"\nport = 0\nonline-mode = false\ndata-dir = {data:?}\n\
             plugins.dir = '{}'\n[worlds.\"orewyn:world\"]\n",
            dir.join("plugins").display(),
        );
        std::fs::write(&config, text).unwrap();
        tokio::process::Command::new(env!("CARGO_BIN_EXE_orewyn"))
            .arg("--config")
            .arg(&config)
            .current_dir(dir)
            .env("NO_COLOR", "1")
            .env("RUST_LOG", "info")
            .env("TERM", "xterm")
            .stdin(screen.side())
            .stdout(screen.side())
            .stderr(screen.side())
            .kill_on_drop(true)
            .spawn()
            .unwrap()
    }

    async fn exits(mut child: tokio::process::Child) {
        let status = tokio::time::timeout(Duration::from_secs(30), child.wait())
            .await
            .expect("the instance stops")
            .unwrap();
        assert!(status.success(), "{status}");
    }

    #[tokio::test]
    async fn tab_completes_and_the_arrow_brings_a_line_back() {
        const LIST: &str = "There are 0 of a max of 20 players online";
        let dir = tempfile::tempdir().unwrap();
        let mut screen = Screen::open();
        let child = instance(dir.path(), &screen);
        screen.shows("> ").await;
        assert!(!screen.is_as_before(), "the editor reads key by key");
        screen.press("lis\t\r");
        screen.shows(LIST).await;
        // Up is the line before, as it was completed.
        screen.press("\x1b[A\r");
        screen.shows(LIST).await;
        // Ctrl-C at the prompt stops the instance.
        screen.press("\x03");
        exits(child).await;
        assert!(screen.is_as_before());
    }

    #[tokio::test]
    async fn a_signal_at_the_prompt_gives_the_terminal_back() {
        let dir = tempfile::tempdir().unwrap();
        let mut screen = Screen::open();
        let child = instance(dir.path(), &screen);
        screen.shows("> ").await;
        let pid = child.id().unwrap().to_string();
        // A SIGINT from outside still reaches the instance, not the editor.
        let sent = std::process::Command::new("kill")
            .args(["-INT", &pid])
            .status()
            .unwrap();
        assert!(sent.success());
        // The shutdown is logged after the prompt is gone.
        screen.shows("shutting down").await;
        exits(child).await;
        assert!(screen.is_as_before());
    }
}
