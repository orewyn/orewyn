//! A vanilla server in a scratch directory, for recording its traffic.

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

use anyhow::{Context, Result, bail};

/// How long the server may take to create its world.
const START_TIMEOUT: Duration = Duration::from_mins(5);

/// The settings of the capture server: offline, so the test client needs
/// no account, and a flat world, so it starts fast.
const PROPERTIES: &str = "online-mode=false
level-type=minecraft\\:flat
spawn-protection=0
white-list=false
enforce-whitelist=false
view-distance=4
simulation-distance=4
motd=orewyn capture
";

pub struct Vanilla {
    child: Child,
    stdin: Option<ChildStdin>,
}

impl Vanilla {
    /// Starts the server of `jar` in a fresh `<cache>/capture-<version>/`
    /// and waits until it is ready.
    pub fn start(java: &str, jar: &Path, cache: &Path, version: &str, port: u16) -> Result<Self> {
        let dir = cache.join(format!("capture-{version}"));
        if dir.exists() {
            fs::remove_dir_all(&dir)?;
        }
        fs::create_dir_all(&dir)?;
        // The caller passed --accept-eula: the person running the task
        // accepts the Minecraft EULA for this local, throwaway server.
        fs::write(dir.join("eula.txt"), "eula=true\n")?;
        fs::write(
            dir.join("server.properties"),
            format!("{PROPERTIES}server-port={port}\n"),
        )?;
        eprintln!("starting the vanilla server in {}", dir.display());
        let mut child = Command::new(java)
            .current_dir(&dir)
            .arg("-jar")
            .arg(jar)
            .arg("nogui")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .with_context(|| format!("could not start {java}"))?;
        let stdin = child.stdin.take();
        let stdout = child.stdout.take().context("no server output")?;
        let (ready, wait) = mpsc::channel();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                if line.contains("Done (") {
                    let _ = ready.send(());
                }
            }
        });
        let mut server = Self { child, stdin };
        if wait.recv_timeout(START_TIMEOUT).is_err() {
            server.stop()?;
            bail!("the vanilla server did not start within {START_TIMEOUT:?}");
        }
        Ok(server)
    }

    /// Runs a console command, such as `execute in minecraft:the_end run tp Capture 0 100 0`.
    pub fn command(&mut self, line: &str) -> Result<()> {
        let stdin = self.stdin.as_mut().context("the server has no console")?;
        stdin.write_all(line.as_bytes())?;
        stdin.write_all(b"\n")?;
        stdin.flush()?;
        Ok(())
    }

    /// Asks the server to stop and waits for it.
    pub fn stop(&mut self) -> Result<()> {
        if let Some(mut stdin) = self.stdin.take() {
            let _ = stdin.write_all(b"stop\n");
        }
        self.child.wait()?;
        Ok(())
    }
}
