//! Chat, commands and the day cycle.

use anyhow::{Result, ensure};

use super::super::driver::Driver;
use super::Scene;

/// Fails unless the client shows a chat line with `text` soon.
fn hear(driver: &mut Driver, scene: &Scene, text: &str) -> Result<()> {
    for _ in 0..50 {
        if scene.heard(text)? {
            return Ok(());
        }
        driver.wait(4)?;
    }
    anyhow::bail!("the chat never showed {text:?}")
}

pub fn chat(driver: &mut Driver, scene: &mut Scene) -> Result<()> {
    driver.ask("chat hello from the real client")?;
    hear(driver, scene, "hello from the real client")
}

pub fn commands(driver: &mut Driver, scene: &mut Scene) -> Result<()> {
    driver.command("seed")?;
    hear(driver, scene, "2024")?;
    driver.command("give @s apple 3")?;
    let held = driver.ask("slot 36")?;
    ensure!(held == "apple 3", "give left {held} in the hotbar");
    driver.command("gamemode creative")?;
    let before = driver.pos()?[0];
    driver.command("tp ~3 ~ ~")?;
    let moved = driver.pos()?[0] - before;
    ensure!(
        (moved - 3.0).abs() < 0.1,
        "tp ~3 ~ ~ moved {moved:.2} blocks"
    );
    driver.command("help")?;
    hear(driver, scene, "gamemode")
}

/// The time of day that the client shows, 0 to 23999.
fn time(driver: &mut Driver) -> Result<i64> {
    Ok(driver.ask("clock")?.parse::<i64>()?.rem_euclid(24_000))
}

/// Sets the time and checks that the client has it and that it goes on.
fn set_time(driver: &mut Driver, name: &str, ticks: i64) -> Result<()> {
    driver.command(&format!("time set {name}"))?;
    let first = time(driver)?;
    ensure!(
        (ticks..ticks + 200).contains(&first),
        "after `time set {name}` the client shows {first}"
    );
    driver.wait(40)?;
    let later = time(driver)?;
    ensure!(later > first + 20, "the time stands still at {later}");
    driver.ask("look -90 -10")?;
    driver.wait(10)?;
    Ok(())
}

pub fn day(driver: &mut Driver, _: &mut Scene) -> Result<()> {
    set_time(driver, "noon", 6_000)
}

pub fn night(driver: &mut Driver, _: &mut Scene) -> Result<()> {
    set_time(driver, "midnight", 18_000)
}
