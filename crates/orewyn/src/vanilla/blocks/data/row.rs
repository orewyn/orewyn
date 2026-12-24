//! One row of the behaviour report.

use serde_json::Value;

/// Hardness, tool need, whether lava lights it and the blast resistance, of one state.
pub(super) type Row = (f32, bool, bool, Option<f32>);
/// Where a row of the report has the blast resistance.
pub(super) const BLAST: usize = 8;

pub(super) fn row(v: &Value) -> Row {
    #[allow(
        clippy::cast_possible_truncation,
        reason = "vanilla's hardness is a float"
    )]
    let hardness = v[0].as_f64().unwrap_or(-1.0) as f32;
    let blast = v[BLAST].as_f64();
    #[allow(
        clippy::cast_possible_truncation,
        reason = "vanilla's resistance is a float"
    )]
    let blast = blast.filter(|b| *b >= 0.0).map(|b| b as f32);
    (hardness, v[1] == 1, v[2] == 1, blast)
}
