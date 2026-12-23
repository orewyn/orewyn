//! Pictures made of points: text in the block font and character art. They
//! stand in the `x`/`y` plane, centred, and read correctly from `+z`.

use alloc::vec::Vec;

use super::{TooMany, limit};
use crate::blocktext::{Font, Spacing};
use crate::geom::Vec3;

#[allow(clippy::cast_precision_loss, reason = "a picture is small")]
fn place(pixels: &[(usize, usize)], pixel: f64) -> Vec<Vec3> {
    let width = pixels.iter().map(|p| p.0).max().unwrap_or(0) as f64;
    let height = pixels.iter().map(|p| p.1).max().unwrap_or(0) as f64;
    pixels
        .iter()
        .map(|&(x, y)| Vec3::new(x as f64 - width / 2.0, height / 2.0 - y as f64, 0.0) * pixel)
        .collect()
}

/// The lit pixels of `message` in the 8×8 font, `pixel` blocks apart.
///
/// # Errors
/// [`TooMany`] when the message is longer than [`crate::blocktext::MAX_CHARS`].
pub fn text(message: &str, pixel: f64) -> Result<Vec<Vec3>, TooMany> {
    let lit = Font::classic()
        .pixels(message, Spacing::Proportional)
        .map_err(|_| TooMany { points: usize::MAX })?;
    let lit: Vec<(usize, usize)> = lit
        .into_iter()
        .map(|(x, y)| {
            (
                usize::try_from(x).unwrap_or(0),
                usize::try_from(y).unwrap_or(0),
            )
        })
        .collect();
    limit(lit.len())?;
    Ok(place(&lit, pixel))
}

/// Character art: every character of `rows` that is in `ink` is a point,
/// `pixel` blocks apart. Draw one picture with one [`crate::fx::Layer`] for
/// each ink to colour it.
///
/// # Errors
/// [`TooMany`] when the art has more than [`super::MAX_POINTS`] characters.
pub fn art(rows: &[&str], ink: &str, pixel: f64) -> Result<Vec<Vec3>, TooMany> {
    limit(rows.iter().map(|r| r.len()).sum())?;
    // Centre on the whole picture, so layers of different inks line up.
    let width = rows.iter().map(|r| r.chars().count()).max().unwrap_or(0);
    let mut lit = Vec::new();
    for (y, row) in rows.iter().enumerate() {
        for (x, c) in row.chars().enumerate() {
            if ink.contains(c) {
                lit.push((x, y));
            }
        }
    }
    #[allow(clippy::cast_precision_loss, reason = "a picture is small")]
    let (cx, cy) = (
        width.saturating_sub(1) as f64 / 2.0,
        rows.len().saturating_sub(1) as f64 / 2.0,
    );
    #[allow(clippy::cast_precision_loss, reason = "a picture is small")]
    Ok(lit
        .into_iter()
        .map(|(x, y)| Vec3::new(x as f64 - cx, cy - y as f64, 0.0) * pixel)
        .collect())
}
