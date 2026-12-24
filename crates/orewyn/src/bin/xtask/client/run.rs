//! One run of the check: the instance, the client on it and then every step.

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::Duration;

use anyhow::{Context, Result, ensure};

use super::launch::{self, JOIN_LIMIT, Running, Session};
use super::report;
use super::steps::{self, Scene};

/// The port of the checked instance.
const PORT: u16 = 25_597;
const PLAYER: &str = "Checker";

pub struct Options {
    pub root: PathBuf,
    pub java: String,
    pub version: String,
    pub out: PathBuf,
    /// Run only the step of this name.
    pub only: Option<String>,
}

pub fn check(options: &Options) -> Result<()> {
    let out = &options.out;
    if out.exists() {
        fs::remove_dir_all(out)?;
    }
    fs::create_dir_all(out)?;
    extract_data_if_missing(options)?;
    let prepared = launch::prepare(&options.root, &options.java, &options.version, out)?;
    let _instance = instance(options)?;
    let session = Session {
        java: &options.java,
        version: &options.version,
        dir: out,
        player: PLAYER,
        address: &format!("127.0.0.1:{PORT}"),
        distance: 5,
    };
    let mut game = launch::start(&prepared, &session)?;
    let driver = &mut game.driver;
    driver.screenshot(&out.join("join.png"))?;
    eprintln!("joined at {:?}", driver.pos()?);
    let mut scene = Scene::new(driver, out.join("client.log"))?;
    let outcomes = steps::run(driver, &mut scene, out, options.only.as_deref());
    let _ = driver.ask("quit");
    report::write(out, &outcomes)?;
    let bugs = outcomes.iter().filter(|o| o.failure.is_some()).count();
    eprintln!("report: {}", out.join("report.md").display());
    ensure!(bugs == 0, "{bugs} of {} steps failed", outcomes.len());
    Ok(())
}

/// The instance reads the vanilla data, which a fresh checkout does not have.
fn extract_data_if_missing(options: &Options) -> Result<()> {
    let data = options.root.join("data/vanilla").join(&options.version);
    if data.join("network.json").exists() {
        return Ok(());
    }
    let args = ["--version", &options.version, "--java", &options.java].map(str::to_owned);
    crate::extract_data::run(&args)
}

/// Builds and starts an instance with a fresh vanilla overworld, and makes the client's
/// player an operator.
fn instance(options: &Options) -> Result<Running> {
    let status = Command::new(env!("CARGO"))
        .current_dir(&options.root)
        .args(["build", "--release", "-p", "orewyn"])
        .status()?;
    ensure!(status.success(), "the instance did not build");
    let dir = options.out.join("instance");
    fs::create_dir_all(&dir)?;
    fs::write(dir.join("orewyn.toml"), config(options))?;
    let log = fs::File::create(options.out.join("instance.log"))?;
    let mut child = Command::new(options.root.join("target/release/orewyn"))
        .current_dir(&dir)
        .stdin(Stdio::piped())
        .stdout(log.try_clone()?)
        .stderr(log)
        .spawn()
        .context("could not start the instance")?;
    let console = child.stdin.as_mut().context("no console")?;
    std::io::Write::write_all(console, format!("op {PLAYER}\n").as_bytes())?;
    let mut running = Running(child);
    listening(&mut running)?;
    Ok(running)
}

/// Waits until the instance accepts connections.
fn listening(instance: &mut Running) -> Result<()> {
    let start = std::time::Instant::now();
    while std::net::TcpStream::connect(("127.0.0.1", PORT)).is_err() {
        ensure!(
            instance.0.try_wait()?.is_none() && start.elapsed() < JOIN_LIMIT,
            "the instance did not start: see instance.log"
        );
        std::thread::sleep(Duration::from_millis(200));
    }
    Ok(())
}

fn config(options: &Options) -> String {
    let data = toml::Value::String(options.root.join("data/vanilla").display().to_string());
    format!(
        "bind = \"127.0.0.1\"\nport = {PORT}\nonline-mode = false\n\
         data-dir = {data}\n\n\
         [worlds.\"orewyn:world\"]\ngenerator = \"vanilla:overworld\"\nseed = \"2024\"\n\
         storage = \"vanilla:anvil\"\npath = \"worlds/world\"\nlighting = \"vanilla:lighting\"\n\
         physics = \"vanilla:physics\"\ngame-mode = \"survival\"\n"
    )
}
