//! The steps of the check, in order. Each one starts at home in survival mode with an empty
//! inventory, and fails with what a player would have seen go wrong.

mod building;
mod containers;
mod moving;
mod talking;

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail, ensure};

use super::driver::Driver;
use super::report::Outcome;

/// Where to look for open ground and for water, from the spawn point.
const SEARCH: [[i32; 2]; 9] = [
    [0, 0],
    [200, 0],
    [-200, 0],
    [0, 200],
    [0, -200],
    [400, 400],
    [-400, 400],
    [400, -400],
    [-400, -400],
];

/// Where the steps happen.
pub struct Scene {
    /// The ground block that the player stands on at home, in the middle of an open square.
    pub home: [i32; 3],
    pub log: PathBuf,
    /// The offsets from home of the blocks that the last step placed, in the order it placed
    /// them. The next step starts by breaking them, so a screenshot still shows them.
    pub built: Vec<[i32; 3]>,
}

/// A step: its name, which also names its screenshot, and what it does.
type Step = (&'static str, fn(&mut Driver, &mut Scene) -> Result<()>);

const STEPS: [Step; 15] = [
    ("walk", moving::walk),
    ("jump", moving::jump),
    ("swim", moving::swim),
    ("climb", moving::climb),
    ("fly", moving::fly),
    ("place", building::place),
    ("dig", building::dig),
    ("chest", containers::chest),
    ("craft", containers::craft),
    ("smelt", containers::smelt),
    ("chat", talking::chat),
    ("commands", talking::commands),
    ("day", talking::day),
    ("night", talking::night),
    // Last: a client that the instance does not tell to stop gliding would fail later steps.
    ("glide", moving::glide),
];

impl Scene {
    /// Finds home near the spawn point, or some hundred blocks away from it.
    pub fn new(driver: &mut Driver, log: PathBuf) -> Result<Self> {
        driver.command("gamemode creative")?;
        for [x, z] in SEARCH {
            driver.command(&format!("tp {x} 140 {z}"))?;
            driver.until("loaded", |v| v == "true")?;
            driver.wait(100)?;
            let found = driver.ask("flat 64")?;
            if found != "none" {
                eprintln!("home is {found}");
                return Ok(Self {
                    home: coordinates(&found)?,
                    log,
                    built: Vec::new(),
                });
            }
        }
        bail!("no open flat ground within reach of the spawn point")
    }

    /// Back to home, in survival mode, with nothing built, held or on screen.
    pub fn reset(&mut self, driver: &mut Driver) -> Result<()> {
        driver.ask("close")?;
        for key in [
            "keyUp",
            "keyJump",
            "keyShift",
            "keySprint",
            "keyAttack",
            "keyUse",
        ] {
            driver.ask(&format!("release {key}"))?;
        }
        building::remove(driver, self)?;
        driver.command("gamemode survival")?;
        driver.command("clear")?;
        driver.command("time set noon")?;
        self.go(driver, [0, 0, 0])?;
        driver.ask("select 0")?;
        Ok(())
    }

    /// Teleports to stand on the block at `home + offset`.
    pub fn go(&self, driver: &mut Driver, offset: [i32; 3]) -> Result<()> {
        let [x, y, z] = self.at(offset);
        teleport(driver, [x, y + 1, z])?;
        driver.until("loaded", |v| v == "true")?;
        driver.wait(20)?;
        Ok(())
    }

    /// The block at `home + offset`.
    pub fn at(&self, offset: [i32; 3]) -> [i32; 3] {
        [
            self.home[0] + offset[0],
            self.home[1] + offset[1],
            self.home[2] + offset[2],
        ]
    }

    /// Whether the client has logged a chat line that holds `text`.
    pub fn heard(&self, text: &str) -> Result<bool> {
        let log = fs::read_to_string(&self.log)?;
        Ok(log
            .lines()
            .any(|line| line.contains("[CHAT]") && line.contains(text)))
    }
}

/// Teleports to the middle of the block at this position.
fn teleport(driver: &mut Driver, [x, y, z]: [i32; 3]) -> Result<()> {
    let (x, z) = (f64::from(x) + 0.5, f64::from(z) + 0.5);
    driver.command(&format!("tp {x} {y} {z}"))
}

/// Three whole numbers, as the agent writes a block position.
fn coordinates(text: &str) -> Result<[i32; 3]> {
    let parts: Vec<i32> = text
        .split(' ')
        .map(str::parse)
        .collect::<Result<_, _>>()
        .context("not a block position")?;
    match parts.try_into() {
        Ok(position) => Ok(position),
        Err(_) => bail!("not a block position: {text}"),
    }
}

/// Fails when the instance sent a position packet since `before`: it refused a move.
fn not_set_back(driver: &mut Driver, before: u32) -> Result<()> {
    let after = driver.corrections()?;
    ensure!(
        after == before,
        "the instance set the player back {} times",
        after - before
    );
    Ok(())
}

/// Runs the steps, or the one called `only`, and takes a screenshot after each.
pub fn run(driver: &mut Driver, scene: &mut Scene, out: &Path, only: Option<&str>) -> Vec<Outcome> {
    let chosen = STEPS
        .iter()
        .filter(|(name, _)| only.is_none_or(|only| only == *name));
    chosen
        .map(|(name, step)| {
            eprintln!("step {name}");
            let result = scene.reset(driver).and_then(|()| step(driver, scene));
            let shot = driver.screenshot(&out.join(format!("{name}.png")));
            let failure = result.and(shot).err().map(|e| format!("{e:#}"));
            if let Some(why) = &failure {
                eprintln!("  bug: {why}");
            }
            Outcome {
                step: name,
                failure,
            }
        })
        .collect()
}
