//! A vanilla server for one reference run, in its own folder.

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};

/// The heap a server may use, unless `JDK_JAVA_OPTIONS` says otherwise. The default, a quarter
/// of the machine's memory, ran out while recording the `structures` sets.
const HEAP: &str = "-Xmx8G";

const START_TIMEOUT: Duration = Duration::from_mins(5);
/// The port of the reference server. The server has no client.
const PORT: u16 = 25_598;

/// How long a console command may take to answer.
const REPLY_TIMEOUT: Duration = Duration::from_mins(2);

pub struct Server {
    child: Child,
    stdin: Option<ChildStdin>,
    /// Every line of the log so far.
    log: Arc<Mutex<Vec<String>>>,
    /// How many replies were asked for, to mark the end of each.
    asked: u32,
}

impl Server {
    /// Starts the server of `jar` in `dir` and waits until it is ready.
    /// `extra` lines go into `server.properties`.
    pub fn start(java: &str, jar: &Path, dir: &Path, seed: i64, extra: &str) -> Result<Self> {
        let mut command = Command::new(java);
        command.arg("-jar").arg(jar).arg("nogui");
        Self::launch(command, dir, seed, extra)
    }

    /// [`Self::start`] with `args` after `nogui`.
    pub fn start_with(
        java: &str,
        jar: &Path,
        dir: &Path,
        seed: i64,
        extra: &str,
        args: &[&str],
    ) -> Result<Self> {
        let mut command = Command::new(java);
        command.arg("-jar").arg(jar).arg("nogui").args(args);
        Self::launch(command, dir, seed, extra)
    }

    /// Starts `command`, a Java command that runs the server, in `dir` and waits until the
    /// server is ready.
    pub fn launch(mut command: Command, dir: &Path, seed: i64, extra: &str) -> Result<Self> {
        fs::create_dir_all(dir)?;
        // The caller passed --accept-eula: the person running the task
        // accepts the Minecraft EULA for this local, throwaway server.
        fs::write(dir.join("eula.txt"), "eula=true\n")?;
        fs::write(
            dir.join("server.properties"),
            format!(
                "online-mode=false\nlevel-seed={seed}\ngenerate-structures=false\n\
                 server-port={PORT}\nview-distance=2\nsimulation-distance=2\n\
                 max-tick-time=-1\nspawn-protection=0\n{extra}"
            ),
        )?;
        if std::env::var_os("JDK_JAVA_OPTIONS").is_none() {
            command.env("JDK_JAVA_OPTIONS", HEAP);
        }
        let mut child = command
            .current_dir(dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .with_context(|| format!("could not start {}", command.get_program().display()))?;
        let stdin = child.stdin.take();
        let stdout = child.stdout.take().context("no server output")?;
        let (ready, wait) = mpsc::channel();
        let log = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&log);
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                if line.contains("Done (") {
                    let _ = ready.send(());
                }
                if let Ok(mut sink) = sink.lock() {
                    sink.push(line);
                }
            }
        });
        let mut server = Self {
            child,
            stdin,
            log,
            asked: 0,
        };
        if wait.recv_timeout(START_TIMEOUT).is_err() {
            server.stop()?;
            bail!("the vanilla server did not start within {START_TIMEOUT:?}");
        }
        Ok(server)
    }

    /// The warnings and errors that the server logged so far, without the
    /// offline-mode notice and "Can't keep up".
    pub fn problems(&self) -> Vec<String> {
        let ignored = [
            "OFFLINE/INSECURE",
            "no attempt to authenticate",
            "While this makes",
            "Can't keep up",
            "To change this",
        ];
        let mut lines = self.lines_from(0);
        lines.retain(|line| {
            (line.contains("/WARN]") || line.contains("/ERROR]"))
                && !ignored.iter().any(|o| line.contains(o))
        });
        lines
    }

    fn lines_from(&self, start: usize) -> Vec<String> {
        self.log
            .lock()
            .map(|log| log.iter().skip(start).cloned().collect())
            .unwrap_or_default()
    }

    /// Runs a console command and returns what the server logged for it: the
    /// lines up to the echo of a `say` that follows it.
    pub fn reply(&mut self, line: &str) -> Result<Vec<String>> {
        let start = self.log.lock().map(|log| log.len()).unwrap_or_default();
        self.asked += 1;
        let mark = format!("orewyn-mark-{}-end", self.asked);
        self.command(line)?;
        self.command(&format!("say {mark}"))?;
        let started = Instant::now();
        loop {
            let mut lines = self.lines_from(start);
            if let Some(end) = lines.iter().position(|l| l.contains(&mark)) {
                lines.truncate(end);
                return Ok(lines);
            }
            if started.elapsed() > REPLY_TIMEOUT {
                bail!("the server did not answer {line:?} within {REPLY_TIMEOUT:?}");
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// Runs a console command.
    pub fn command(&mut self, line: &str) -> Result<()> {
        let stdin = self.stdin.as_mut().context("the server has no console")?;
        stdin.write_all(line.as_bytes())?;
        stdin.write_all(b"\n")?;
        stdin.flush()?;
        Ok(())
    }

    /// Waits for a server that halts by itself, and fails if it did not exit cleanly.
    pub fn wait(mut self) -> Result<()> {
        let status = self.child.wait()?;
        if !status.success() {
            bail!("the server failed with {status}: {:#?}", self.problems());
        }
        Ok(())
    }

    /// Stops the server and waits for it to save and exit. Fails if it ran out of memory or
    /// did not exit cleanly, because what it saved may then be incomplete.
    pub fn stop(&mut self) -> Result<()> {
        if let Some(mut stdin) = self.stdin.take() {
            let _ = stdin.write_all(b"stop\n");
        }
        let status = self.child.wait()?;
        if let Some(why) = failure(status.success(), &self.lines_from(0)) {
            bail!("the vanilla server failed ({status}), do not trust its world: {why}");
        }
        Ok(())
    }
}

/// Why a stopped server's world is not to be trusted, if it is not. An `OutOfMemoryError` can
/// kill one thread only, and the server then still exits cleanly.
fn failure(clean_exit: bool, log: &[String]) -> Option<String> {
    let oom = log
        .iter()
        .find(|l| l.contains("java.lang.OutOfMemoryError"));
    match oom {
        Some(line) => Some(line.clone()),
        None => (!clean_exit).then(|| "it did not exit cleanly".to_owned()),
    }
}

#[cfg(test)]
mod tests {
    use super::failure;

    #[test]
    fn a_server_that_ran_out_of_memory_or_crashed_is_not_trusted() {
        let oom = ["[Worker/ERROR]: java.lang.OutOfMemoryError: Java heap space".to_owned()];
        assert_eq!(failure(true, &oom), Some(oom[0].clone()));
        assert!(failure(false, &[]).is_some());
        assert_eq!(failure(true, &["Done (1.0s)!".to_owned()]), None);
    }
}
