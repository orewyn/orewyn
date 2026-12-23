//! A chest, a crafting table and a furnace.

use anyhow::{Result, ensure};

use super::super::driver::Driver;
use super::Scene;
use super::building::{self, Face, expect_block};

/// Where the station stands, from home.
const SPOT: [i32; 3] = [2, 1, 0];

/// Places `station` beside home and leaves the hands empty.
fn set_up(driver: &mut Driver, scene: &mut Scene, station: &str) -> Result<()> {
    driver.command(&format!("give @s {station}"))?;
    building::build(driver, scene, [2, 0, 0], Face::Top)?;
    expect_block(driver, scene.at(SPOT), station)?;
    driver.command("clear")
}

/// Right-clicks the station and waits for its screen.
fn open(driver: &mut Driver, scene: &Scene, screen: &str) -> Result<()> {
    building::use_on(driver, scene.at(SPOT), Face::West)?;
    driver.until("screen", |s| s == screen)?;
    driver.wait(5)?;
    Ok(())
}

/// Clicks a slot of the open screen: button 0 is the left one.
fn click(driver: &mut Driver, slot: u32, button: u32, input: &str) -> Result<()> {
    driver.ask(&format!("click {slot} {button} {input}"))?;
    driver.wait(5)?;
    Ok(())
}

/// What the slot holds, a second after the last click.
fn expect_slot(driver: &mut Driver, slot: u32, item: &str) -> Result<()> {
    driver.wait(20)?;
    let found = driver.ask(&format!("slot {slot}"))?;
    ensure!(found == item, "slot {slot} holds {found}, not {item}");
    Ok(())
}

pub fn chest(driver: &mut Driver, scene: &mut Scene) -> Result<()> {
    set_up(driver, scene, "chest")?;
    driver.command("give @s diamond 5")?;
    open(driver, scene, "ContainerScreen")?;
    // Slot 54 is the first of the hotbar below a chest.
    click(driver, 54, 0, "QUICK_MOVE")?;
    expect_slot(driver, 0, "diamond 5")?;
    driver.ask("close")?;
    driver.wait(10)?;
    open(driver, scene, "ContainerScreen")?;
    expect_slot(driver, 0, "diamond 5")
}

pub fn craft(driver: &mut Driver, scene: &mut Scene) -> Result<()> {
    set_up(driver, scene, "crafting_table")?;
    driver.command("give @s oak_log")?;
    open(driver, scene, "CraftingScreen")?;
    // Slot 37 is the first of the hotbar, 1 the first of the grid and 0 the result.
    click(driver, 37, 0, "PICKUP")?;
    click(driver, 1, 0, "PICKUP")?;
    expect_slot(driver, 0, "oak_planks 4")?;
    click(driver, 0, 0, "QUICK_MOVE")?;
    expect_slot(driver, 45, "oak_planks 4")
}

pub fn smelt(driver: &mut Driver, scene: &mut Scene) -> Result<()> {
    set_up(driver, scene, "furnace")?;
    driver.command("give @s raw_iron")?;
    driver.command("give @s coal")?;
    open(driver, scene, "FurnaceScreen")?;
    // Slots 30 and 31 are the first two of the hotbar below a furnace.
    click(driver, 30, 0, "QUICK_MOVE")?;
    click(driver, 31, 0, "QUICK_MOVE")?;
    // One item takes 200 ticks.
    driver.wait(240)?;
    expect_slot(driver, 2, "iron_ingot 1")
}
