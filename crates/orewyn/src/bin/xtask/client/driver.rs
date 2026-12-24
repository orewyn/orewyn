//! The task's end of the line protocol that `ClientDriver.java` speaks.

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};

/// How often a condition is looked at.
const POLL: Duration = Duration::from_millis(200);
/// How long a condition may take before a step gives up. A software renderer is slow.
const PATIENCE: Duration = Duration::from_secs(30);

pub struct Driver {
    reader: BufReader<TcpStream>,
    writer: TcpStream,
}

impl Driver {
    /// Waits for the agent to connect to `listener`.
    pub fn accept(listener: &TcpListener, limit: Duration) -> Result<Self> {
        listener.set_nonblocking(true)?;
        let start = Instant::now();
        loop {
            match listener.accept() {
                Ok((stream, _)) => {
                    stream.set_nonblocking(false)?;
                    stream.set_read_timeout(Some(Duration::from_secs(90)))?;
                    let reader = BufReader::new(stream.try_clone()?);
                    return Ok(Self {
                        reader,
                        writer: stream,
                    });
                }
                Err(_) if start.elapsed() < limit => std::thread::sleep(POLL),
                Err(error) => return Err(error).context("the client did not start"),
            }
        }
    }

    /// Sends one command and returns what the agent answered.
    pub fn ask(&mut self, line: &str) -> Result<String> {
        writeln!(self.writer, "{line}")?;
        let mut answer = String::new();
        if self.reader.read_line(&mut answer)? == 0 {
            bail!("the client closed the connection at {line:?}");
        }
        let answer = answer.trim_end_matches(['\n', '\r']);
        match answer.split_once(' ') {
            Some(("ok", text)) => Ok(text.to_owned()),
            _ if answer == "ok" => Ok(String::new()),
            _ => bail!("{line:?}: {answer}"),
        }
    }

    /// Asks `query` until `wanted` accepts the answer, which it returns. After the patience
    /// runs out the error names the last answer.
    pub fn until(&mut self, query: &str, wanted: impl Fn(&str) -> bool) -> Result<String> {
        let start = Instant::now();
        loop {
            let answer = self.ask(query);
            if let Ok(text) = &answer
                && wanted(text)
            {
                return answer;
            }
            if start.elapsed() >= PATIENCE {
                bail!(
                    "{query:?} stayed at {:?}",
                    answer.map_err(|e| e.to_string())
                );
            }
            std::thread::sleep(POLL);
        }
    }

    /// Lets the client run for `ticks` ticks of the game.
    pub fn wait(&mut self, ticks: usize) -> Result<()> {
        self.press("none", &"0".repeat(ticks))
    }

    /// Holds a key mapping of the client's options, such as `keyUp`, down on each tick that
    /// `pattern` marks with `1`, and returns when the pattern has run.
    pub fn press(&mut self, key: &str, pattern: &str) -> Result<()> {
        self.ask(&format!("press {key} {pattern}"))?;
        Ok(())
    }

    /// Holds a key down for `ticks` ticks.
    pub fn hold(&mut self, key: &str, ticks: usize) -> Result<()> {
        self.press(key, &"1".repeat(ticks))
    }

    /// Presses a key once, as a click of the mouse or a tap of the key.
    pub fn tap(&mut self, key: &str) -> Result<()> {
        self.ask(&format!("tap {key}"))?;
        self.wait(4)
    }

    /// Where the player is.
    pub fn pos(&mut self) -> Result<[f64; 3]> {
        let text = self.ask("pos")?;
        let mut parts = text.split(' ').map(str::parse::<f64>);
        let mut next = || {
            parts
                .next()
                .context("short position")?
                .context("not a number")
        };
        Ok([next()?, next()?, next()?])
    }

    /// Position packets that the instance sent since the first command.
    pub fn corrections(&mut self) -> Result<u32> {
        Ok(self.ask("corrections")?.parse()?)
    }

    /// Sends a command and waits until the instance had time to answer it.
    pub fn command(&mut self, line: &str) -> Result<()> {
        self.ask(&format!("command {line}"))?;
        self.wait(10)
    }

    pub fn screenshot(&mut self, path: &Path) -> Result<()> {
        self.ask(&format!("screenshot {}", path.display()))?;
        Ok(())
    }
}
