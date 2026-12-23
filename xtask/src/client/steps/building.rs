//! Placing and digging blocks, through the client's own aim and buttons.

use anyhow::{Result, ensure};

use super::super::driver::Driver;
use super::Scene;

/// A face of a block that a player at home can see.
#[derive(Clone, Copy)]
pub enum Face {
    Top,
    West,
}

/// Looks at the middle of the face.
fn aim(driver: &mut Driver, [x, y, z]: [i32; 3], face: Face) -> Result<()> {
    let (x, y, z) = (f64::from(x), f64::from(y), f64::from(z));
    let [x, y, z] = match face {
        Face::Top => [x + 0.5, y + 1.0, z + 0.5],
        Face::West => [x, y + 0.5, z + 0.5],
    };
    driver.ask(&format!("aim {x} {y} {z}"))?;
    driver.wait(3)?;
    Ok(())
}

/// Right-clicks the face, with whatever is in the hand.
pub fn use_on(driver: &mut Driver, block: [i32; 3], face: Face) -> Result<()> {
    aim(driver, block, face)?;
    driver.tap("keyUse")?;
    driver.wait(6)?;
    Ok(())
}

/// The block is there a second later too: the instance did not take back what the client
/// predicted.
pub fn expect_block(driver: &mut Driver, [x, y, z]: [i32; 3], name: &str) -> Result<()> {
    driver.wait(20)?;
    let found = driver.ask(&format!("block {x} {y} {z}"))?;
    ensure!(
        found == name,
        "expected {name} at {x} {y} {z}, found {found}"
    );
    Ok(())
}

/// Breaks what the last step built, the newest block first, in creative mode.
pub fn remove(driver: &mut Driver, scene: &mut Scene) -> Result<()> {
    if scene.built.is_empty() {
        return Ok(());
    }
    driver.command("gamemode creative")?;
    scene.go(driver, [0, 0, 0])?;
    while let Some(offset) = scene.built.pop() {
        let [x, y, z] = scene.at(offset);
        let (fx, fy, fz) = (f64::from(x), f64::from(y), f64::from(z));
        driver.ask(&format!("aim {} {} {}", fx + 0.5, fy + 0.5, fz + 0.5))?;
        driver.wait(3)?;
        if driver.ask(&format!("block {x} {y} {z}"))? != "air" {
            driver.tap("keyAttack")?;
        }
    }
    Ok(())
}

/// Right-clicks the face and remembers that a block now stands at `offset` from home.
pub fn build(driver: &mut Driver, scene: &mut Scene, against: [i32; 3], face: Face) -> Result<()> {
    let [x, y, z] = against;
    let offset = match face {
        Face::Top => [x, y + 1, z],
        Face::West => [x - 1, y, z],
    };
    use_on(driver, scene.at(against), face)?;
    scene.built.push(offset);
    Ok(())
}

pub fn place(driver: &mut Driver, scene: &mut Scene) -> Result<()> {
    driver.command("give @s oak_planks 4")?;
    build(driver, scene, [2, 0, 0], Face::Top)?;
    expect_block(driver, scene.at([2, 1, 0]), "oak_planks")?;
    let left = driver.ask("slot 36")?;
    ensure!(
        left == "oak_planks 3",
        "the hotbar holds {left} after one block"
    );
    Ok(())
}

pub fn dig(driver: &mut Driver, scene: &mut Scene) -> Result<()> {
    driver.command("give @s dirt")?;
    build(driver, scene, [2, 0, 0], Face::Top)?;
    let placed = scene.at([2, 1, 0]);
    expect_block(driver, placed, "dirt")?;
    driver.command("clear")?;
    let [x, y, z] = placed;
    aim(driver, placed, Face::West)?;
    driver.ask("hold keyAttack")?;
    let gone = driver.until(&format!("block {x} {y} {z}"), |b| b == "air");
    driver.ask("release keyAttack")?;
    gone?;
    expect_block(driver, placed, "air")
}
