//! Walking, jumping, swimming, climbing, gliding and flying.

use anyhow::{Context, Result, ensure};

use super::super::driver::Driver;
use super::{SEARCH, Scene, building, coordinates, not_set_back, teleport};

/// The yaw that faces east, towards growing x.
const EAST: f32 = -90.0;

fn face_east(driver: &mut Driver) -> Result<()> {
    driver.ask(&format!("look {EAST} 0"))?;
    Ok(())
}

pub fn walk(driver: &mut Driver, _: &mut Scene) -> Result<()> {
    face_east(driver)?;
    let (start, before) = (driver.pos()?, driver.corrections()?);
    driver.hold("keyUp", 20)?;
    driver.wait(20)?;
    let walked = driver.pos()?[0] - start[0];
    ensure!(walked > 2.0, "walked only {walked:.2} blocks in a second");
    not_set_back(driver, before)
}

pub fn jump(driver: &mut Driver, _: &mut Scene) -> Result<()> {
    let (start, before) = (driver.pos()?, driver.corrections()?);
    driver.ask("hold keyJump")?;
    let up = driver.until("pos", |p| height(p) > start[1] + 0.3);
    driver.ask("release keyJump")?;
    up?;
    driver.until("flags", |f| f.contains("ground=true"))?;
    not_set_back(driver, before)
}

fn height(pos: &str) -> f64 {
    pos.split(' ')
        .nth(1)
        .and_then(|y| y.parse().ok())
        .unwrap_or(f64::MIN)
}

/// Water with water below it, near home or some hundred blocks away.
fn find_water(driver: &mut Driver) -> Result<[i32; 3]> {
    for [x, z] in SEARCH {
        driver.command(&format!("tp {x} 140 {z}"))?;
        driver.until("loaded", |v| v == "true")?;
        driver.wait(100)?;
        let found = driver.ask("find water 64")?;
        if found != "none" {
            return coordinates(&found);
        }
    }
    anyhow::bail!("no deep water within reach of the spawn point")
}

pub fn swim(driver: &mut Driver, _: &mut Scene) -> Result<()> {
    driver.command("gamemode creative")?;
    let [x, y, z] = find_water(driver)?;
    teleport(driver, [x, y, z])?;
    driver.command("gamemode survival")?;
    driver.until("flags", |f| f.contains("water=true"))?;
    face_east(driver)?;
    let (start, before) = (driver.pos()?, driver.corrections()?);
    driver.ask("hold keyJump")?;
    driver.hold("keyUp", 40)?;
    driver.ask("release keyJump")?;
    let swum = driver.pos()?[0] - start[0];
    ensure!(swum > 0.5, "swam only {swum:.2} blocks in two seconds");
    not_set_back(driver, before)
}

pub fn climb(driver: &mut Driver, scene: &mut Scene) -> Result<()> {
    driver.command("gamemode creative")?;
    driver.command("give @s stone")?;
    for level in 0..2 {
        building::build(driver, scene, [2, level, 0], building::Face::Top)?;
    }
    driver.command("clear")?;
    driver.command("give @s ladder")?;
    for level in 1..3 {
        building::build(driver, scene, [2, level, 0], building::Face::West)?;
    }
    building::expect_block(driver, scene.at([1, 2, 0]), "ladder")?;
    driver.command("gamemode survival")?;
    face_east(driver)?;
    let (start, before) = (driver.pos()?, driver.corrections()?);
    driver.ask("hold keyUp")?;
    let climbed = driver.until("pos", |p| height(p) > start[1] + 1.9);
    driver.ask("release keyUp")?;
    climbed?;
    not_set_back(driver, before)
}

/// Glides from high up, then lands, which only the instance can tell the client.
pub fn glide(driver: &mut Driver, scene: &mut Scene) -> Result<()> {
    driver.command("give @s elytra")?;
    driver.tap("keyUse")?;
    scene.go(driver, [0, 80, 0])?;
    let before = driver.corrections()?;
    face_east(driver)?;
    driver.hold("keyJump", 3)?;
    driver.until("flags", |f| f.contains("gliding=true"))?;
    let start = driver.pos()?;
    driver.wait(30)?;
    let gone = driver.pos()?[0] - start[0];
    ensure!(gone > 5.0, "glided only {gone:.2} blocks in 30 ticks");
    not_set_back(driver, before)?;
    driver.command("gamemode creative")?;
    scene.go(driver, [0, 0, 0])?;
    driver.command("gamemode survival")?;
    driver
        .until("flags", |f| {
            f.contains("ground=true") && f.contains("gliding=false")
        })
        .context("the client still glides after it has landed")?;
    Ok(())
}

pub fn fly(driver: &mut Driver, _: &mut Scene) -> Result<()> {
    driver.command("gamemode creative")?;
    let before = driver.corrections()?;
    // Two taps within seven ticks.
    driver.press("keyJump", "1100110")?;
    driver.until("flags", |f| f.contains("flying=true"))?;
    let start = driver.pos()?;
    driver.hold("keyJump", 20)?;
    face_east(driver)?;
    driver.hold("keyUp", 20)?;
    driver.wait(20)?;
    let end = driver.pos()?;
    ensure!(end[1] - start[1] > 3.0, "did not fly up");
    ensure!(end[0] - start[0] > 3.0, "did not fly forward");
    not_set_back(driver, before)
}
