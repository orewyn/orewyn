//! The text `x y z` of the functions that take a position as text.

use alloc::format;
use alloc::vec::Vec;

use crate::error::Error;

/// The position that `text` names. It is `None` when `text` is empty, which leaves the choice
/// to the instance.
pub(crate) fn spawn_of(text: &str) -> Result<Option<(f64, f64, f64)>, Error> {
    if text.trim().is_empty() {
        return Ok(None);
    }
    let numbers: Result<Vec<f64>, _> = text.split_whitespace().map(str::parse).collect();
    match numbers.as_deref() {
        Ok(&[x, y, z]) if x.is_finite() && y.is_finite() && z.is_finite() => Ok(Some((x, y, z))),
        _ => Err(Error::new(format!("`{text}` is not a position `x y z`"))),
    }
}

#[cfg(test)]
mod tests {
    use super::spawn_of;

    #[test]
    fn a_position_is_three_finite_numbers() {
        assert_eq!(spawn_of("1 -2.5 3").ok(), Some(Some((1.0, -2.5, 3.0))));
        assert_eq!(spawn_of(" ").ok(), Some(None));
        for wrong in ["1 2", "1 2 nan", "1 2 3 4", "a b c"] {
            assert!(spawn_of(wrong).is_err(), "{wrong}");
        }
    }
}
