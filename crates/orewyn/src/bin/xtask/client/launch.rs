//! The client and the virtual display it draws on, started the same way by the check and the
//! screenshot tool.

use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail, ensure};

use super::agent;
use super::driver::Driver;
use super::fetch::{self, Client};

/// A software renderer and a cold start take minutes.
pub const JOIN_LIMIT: Duration = Duration::from_mins(5);
const LAVAPIPE: &str = "/opt/lavapipe/lvp_icd.json";

/// The client's settings: no questions on the first start, no sound, and it goes on without
/// the focus of a window manager.
const CLIENT_OPTIONS: &str = "pauseOnLostFocus:false\nonboardAccessibility:false\n\
tutorialStep:none\nskipMultiplayerWarning:true\njoinedFirstServer:true\nnarrator:0\n\
soundCategory_master:0.0\nmaxFps:30\nfov:0.0\n";

/// A process that is killed when the run ends, however it ends.
pub struct Running(pub Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// The downloaded client and the agent jar built for it.
pub struct Prepared {
    client: Client,
    agent: PathBuf,
}

/// Where the client runs and what it joins.
pub struct Session<'a> {
    pub java: &'a str,
    pub version: &'a str,
    /// Holds the game folder and `client.log`.
    pub dir: &'a Path,
    pub player: &'a str,
    pub address: &'a str,
    /// Render and simulation distance, in chunks.
    pub distance: u32,
}

/// Downloads the client and compiles the agent into `dir`.
pub fn prepare(root: &Path, java: &str, version: &str, dir: &Path) -> Result<Prepared> {
    let client = fetch::fetch(&root.join(".cache"), version)?;
    crate::extract_data::generator::check_java(java, client.java_major)?;
    let agent = agent::build(java, root, &client, dir)?;
    Ok(Prepared { client, agent })
}

/// The client, on its display, with the agent connected. Dropping it ends both.
pub struct Game {
    pub driver: Driver,
    _client: Running,
    _display: Option<Running>,
}

/// Starts the client and waits until it is in the world with its chunk shown.
pub fn start(prepared: &Prepared, session: &Session) -> Result<Game> {
    let (display_process, display) = display()?;
    let listener = std::net::TcpListener::bind("127.0.0.1:0")?;
    let port = listener.local_addr()?.port();
    let client = launch(prepared, session, port, &display)?;
    let mut driver = Driver::accept(&listener, JOIN_LIMIT)?;
    join(&mut driver)?;
    Ok(Game {
        driver,
        _client: client,
        _display: display_process,
    })
}

/// Waits until the client is in the world, or fails with why the instance turned it away.
fn join(driver: &mut Driver) -> Result<()> {
    let start = Instant::now();
    loop {
        let status = driver.ask("status").unwrap_or_default();
        if let Some(reason) = status.strip_prefix("disconnected ") {
            bail!("the client was disconnected: {reason}");
        }
        if status == "joined" && driver.ask("loaded").ok().as_deref() == Some("true") {
            return driver.wait(100);
        }
        ensure!(
            start.elapsed() < JOIN_LIMIT,
            "the client did not join: see client.log"
        );
        std::thread::sleep(Duration::from_secs(1));
    }
}

/// The X display to draw on: the one in `DISPLAY`, or a virtual one of our own.
fn display() -> Result<(Option<Running>, String)> {
    if let Ok(display) = std::env::var("DISPLAY") {
        return Ok((None, display));
    }
    // `-displayfd` picks a free display, so two runs do not meet on one.
    let child = Command::new("Xvfb")
        .args(["-displayfd", "1", "-screen", "0", "1280x720x24"])
        .args(["-nolisten", "tcp"])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .context("could not start Xvfb: install it, or set DISPLAY")?;
    let mut running = Running(child);
    let stdout = running.0.stdout.take().context("no output from Xvfb")?;
    let mut number = String::new();
    BufReader::new(stdout).read_line(&mut number)?;
    let number = number.trim();
    ensure!(!number.is_empty(), "Xvfb did not start: set DISPLAY");
    Ok((Some(running), format!(":{number}")))
}

fn launch(prepared: &Prepared, session: &Session, port: u16, display: &str) -> Result<Running> {
    let client = &prepared.client;
    let dir = session.dir.join("game");
    fs::create_dir_all(&dir)?;
    let distance = session.distance;
    fs::write(
        dir.join("options.txt"),
        format!("{CLIENT_OPTIONS}renderDistance:{distance}\nsimulationDistance:{distance}\n"),
    )?;
    let log = fs::File::create(session.dir.join("client.log"))?;
    let mut command = Command::new(session.java);
    command
        .current_dir(&dir)
        .env("DISPLAY", display)
        .arg(format!("-javaagent:{}={port}", prepared.agent.display()))
        .args(["-Xmx2G", "-XX:StackShadowPages=32"])
        // The client draws in software here, which it refuses unless told to.
        .arg("-Drenderpearl.vulkan.allowcpudevice=true")
        .arg("--enable-native-access=ALL-UNNAMED")
        .args(["--add-exports", "java.base/jdk.internal.misc=ALL-UNNAMED"])
        .arg("-cp")
        .arg(std::env::join_paths(&client.classpath)?)
        .arg(&client.main_class)
        .args(["--username", session.player, "--accessToken", "0"])
        .args(["--version", session.version, "--versionType", "release"])
        .arg("--gameDir")
        .arg(&dir)
        .arg("--assetsDir")
        .arg(&client.assets)
        .args(["--assetIndex", &client.asset_index])
        .args(["--width", "1280", "--height", "720"])
        .args(["--quickPlayMultiplayer", session.address])
        .stdout(log.try_clone()?)
        .stderr(log);
    if std::env::var_os("VK_DRIVER_FILES").is_none()
        && std::env::var_os("VK_ICD_FILENAMES").is_none()
        && Path::new(LAVAPIPE).exists()
    {
        command.env("VK_ICD_FILENAMES", LAVAPIPE);
    }
    Ok(Running(
        command.spawn().context("could not start the client")?,
    ))
}
