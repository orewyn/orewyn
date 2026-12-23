//! One run: the downloads, the instance, a display, the client and then every step.

use std::fs;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use anyhow::{Context, Result, ensure};

use super::driver::Driver;
use super::fetch::{self, Client};
use super::steps::{self, Scene};
use super::{agent, report};

/// The port of the checked instance.
const PORT: u16 = 25_597;
const PLAYER: &str = "Checker";
/// A software renderer and a cold start take minutes.
const JOIN_LIMIT: Duration = Duration::from_mins(5);
const LAVAPIPE: &str = "/opt/lavapipe/lvp_icd.json";

pub struct Options {
    pub root: PathBuf,
    pub java: String,
    pub version: String,
    pub out: PathBuf,
    /// Run only the step of this name.
    pub only: Option<String>,
}

/// A process that is killed when the run ends, however it ends.
struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

pub fn check(options: &Options) -> Result<()> {
    let out = &options.out;
    if out.exists() {
        fs::remove_dir_all(out)?;
    }
    fs::create_dir_all(out)?;
    extract_data_if_missing(options)?;
    let client = fetch::fetch(&options.root.join(".cache"), &options.version)?;
    crate::extract_data::generator::check_java(&options.java, client.java_major)?;
    let jar = agent::build(&options.java, &options.root, &client, out)?;
    let _instance = instance(options)?;
    let display = display()?;
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let port = listener.local_addr()?.port();
    let _client = launch(options, &client, &jar, port, &display.1)?;
    let mut driver = Driver::accept(&listener, JOIN_LIMIT)?;
    join(&mut driver)?;
    driver.screenshot(&out.join("join.png"))?;
    eprintln!("joined at {:?}", driver.pos()?);
    let mut scene = Scene::new(&mut driver, out.join("client.log"))?;
    let outcomes = steps::run(&mut driver, &mut scene, out, options.only.as_deref());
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

/// Waits until the client is in the world with its chunk shown.
fn join(driver: &mut Driver) -> Result<()> {
    let start = std::time::Instant::now();
    while driver.ask("loaded").ok().as_deref() != Some("true") {
        ensure!(
            start.elapsed() < JOIN_LIMIT,
            "the client did not join: see client.log"
        );
        std::thread::sleep(Duration::from_secs(1));
    }
    driver.wait(100)?;
    Ok(())
}

/// Builds and starts an instance with a fresh vanilla overworld, and makes the client's
/// player an operator.
fn instance(options: &Options) -> Result<Running> {
    let status = Command::new(env!("CARGO"))
        .current_dir(&options.root)
        .args(["build", "--release", "-p", "loam-server"])
        .status()?;
    ensure!(status.success(), "the instance did not build");
    let dir = options.out.join("instance");
    fs::create_dir_all(&dir)?;
    fs::write(dir.join("loam.toml"), config(options))?;
    let log = fs::File::create(options.out.join("instance.log"))?;
    let mut child = Command::new(options.root.join("target/release/loam-server"))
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
         [worlds.\"loam:world\"]\ngenerator = \"vanilla:overworld\"\nseed = \"2024\"\n\
         storage = \"vanilla:anvil\"\npath = \"worlds/world\"\nlighting = \"vanilla:lighting\"\n\
         physics = \"vanilla:physics\"\ngame-mode = \"survival\"\n"
    )
}

/// The X display to draw on: the one in `DISPLAY`, or a virtual one of our own.
fn display() -> Result<(Option<Running>, String)> {
    if let Ok(display) = std::env::var("DISPLAY") {
        return Ok((None, display));
    }
    let mut child = Command::new("Xvfb")
        .args([":97", "-screen", "0", "1280x720x24", "-nolisten", "tcp"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .context("could not start Xvfb: install it, or set DISPLAY")?;
    std::thread::sleep(Duration::from_secs(1));
    ensure!(
        child.try_wait()?.is_none(),
        "Xvfb could not use display :97: set DISPLAY"
    );
    Ok((Some(Running(child)), ":97".to_owned()))
}

/// The client's settings: no questions on the first start, no sound, and it goes on without
/// the focus of a window manager.
const CLIENT_OPTIONS: &str = "pauseOnLostFocus:false\nonboardAccessibility:false\n\
tutorialStep:none\nskipMultiplayerWarning:true\njoinedFirstServer:true\nnarrator:0\n\
soundCategory_master:0.0\nrenderDistance:5\nsimulationDistance:5\nmaxFps:30\nfov:0.0\n";

fn launch(
    options: &Options,
    client: &Client,
    agent: &Path,
    port: u16,
    display: &str,
) -> Result<Running> {
    let dir = options.out.join("game");
    fs::create_dir_all(&dir)?;
    fs::write(dir.join("options.txt"), CLIENT_OPTIONS)?;
    let log = fs::File::create(options.out.join("client.log"))?;
    let mut command = Command::new(&options.java);
    command
        .current_dir(&dir)
        .env("DISPLAY", display)
        .arg(format!("-javaagent:{}={port}", agent.display()))
        .args(["-Xmx2G", "-XX:StackShadowPages=32"])
        // The check draws in software, which the client refuses unless told to.
        .arg("-Drenderpearl.vulkan.allowcpudevice=true")
        .arg("--enable-native-access=ALL-UNNAMED")
        .args(["--add-exports", "java.base/jdk.internal.misc=ALL-UNNAMED"])
        .arg("-cp")
        .arg(std::env::join_paths(&client.classpath)?)
        .arg(&client.main_class)
        .args(["--username", PLAYER, "--accessToken", "0"])
        .args(["--version", &options.version, "--versionType", "release"])
        .arg("--gameDir")
        .arg(&dir)
        .arg("--assetsDir")
        .arg(&client.assets)
        .args(["--assetIndex", &client.asset_index])
        .args(["--width", "1280", "--height", "720"])
        .args(["--quickPlayMultiplayer", &format!("127.0.0.1:{PORT}")])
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
