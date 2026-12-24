//! `compileSampler` for the composite function types: `interval_select`, `find_top_surface`,
//! `upscale` and `old_blended_noise`.

use crate::vanilla::worldgen::math::java;
use std::sync::Arc;

use serde_json::Value;

use super::compile::{Builder, float};
use super::misc::{FindTop, IntervalSelect};
use super::node::{Node, NoiseRef};
use super::upscale::{Axis, Upscale};
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::noise::create_fbm_set;

pub(super) fn interval_select(b: &mut Builder, v: &Value) -> Result<Node, DataError> {
    let ty = "interval_select";
    let input = b.child(v, "input", ty)?.id;
    let thresholds = v
        .get("thresholds")
        .and_then(Value::as_array)
        .ok_or_else(|| DataError::invalid("interval_select: missing `thresholds`"))?
        .iter()
        .map(|t| {
            t.as_f64()
                .map(java::d2f)
                .ok_or_else(|| DataError::invalid("interval_select: bad threshold"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let functions = v
        .get("functions")
        .and_then(Value::as_array)
        .ok_or_else(|| DataError::invalid("interval_select: missing `functions`"))?;
    if functions.len() != thresholds.len() + 1 {
        return Err(DataError::invalid(
            "interval_select: needs one function more than thresholds",
        ));
    }
    let samplers = functions
        .iter()
        .map(|f| Ok(b.node(f)?.id))
        .collect::<Result<Vec<_>, DataError>>()?;
    Ok(Node::IntervalSelect(IntervalSelect {
        input,
        thresholds,
        samplers,
    }))
}

pub(super) fn find_top_surface(b: &mut Builder, v: &Value) -> Result<Node, DataError> {
    let ty = "find_top_surface";
    let int = |key: &str| {
        v.get(key)
            .and_then(Value::as_i64)
            .and_then(|n| i32::try_from(n).ok())
            .ok_or_else(|| DataError::invalid(format!("{ty}: missing integer `{key}`")))
    };
    let cell_height = int("cell_height")?;
    if cell_height <= 0 {
        return Err(DataError::invalid(
            "find_top_surface: cell_height must be positive",
        ));
    }
    let top = FindTop {
        density: b.child(v, "density", ty)?.id,
        upper_bound: b.child(v, "upper_bound", ty)?.id,
        lower_bound: int("lower_bound")?,
        cell_height,
    };
    let top = b.add(Node::FindTop(top));
    Ok(Node::SliceY(top.id, 0))
}

pub(super) fn upscale(b: &mut Builder, v: &Value) -> Result<Node, DataError> {
    let ty = "upscale";
    let input = b.child(v, "input", ty)?.id;
    let read_axis = |key: &str| -> Result<Axis, DataError> {
        let a = v
            .get(key)
            .ok_or_else(|| DataError::invalid(format!("upscale: missing `{key}`")))?;
        let mode = a.get("mode").and_then(Value::as_str).unwrap_or_default();
        let mode = mode.strip_prefix("minecraft:").unwrap_or(mode);
        let linear = match mode {
            "interpolate_linear" => true,
            "nearest_neighbor" => false,
            other => {
                return Err(DataError::invalid(format!(
                    "upscale: mode `{other}` is not ported yet"
                )));
            }
        };
        let cell_size = a
            .get("cell_size")
            .and_then(Value::as_i64)
            .and_then(|n| i32::try_from(n).ok())
            .filter(|n| (1..=64).contains(n))
            .ok_or_else(|| DataError::invalid("upscale: cell_size must be 1 to 64"))?;
        Ok(Axis { linear, cell_size })
    };
    let axes = [read_axis("x")?, read_axis("y")?, read_axis("z")?];
    if axes.iter().all(|a| !a.linear) {
        // ponytail: vanilla has a NearestNeighborSampler for this; no shipped function uses it.
        return Err(DataError::invalid(
            "upscale: all-nearest-neighbour is not ported yet",
        ));
    }
    Ok(Node::Upscale(Upscale { input, axes }))
}

/// `BlendedNoise.compileSampler`: two limit noises blended by a third.
pub(super) fn old_blended_noise(b: &mut Builder, v: &Value) -> Result<Node, DataError> {
    let ty = "old_blended_noise";
    let xz_scale = float(v, "xz_scale", ty)?;
    let y_scale = float(v, "y_scale", ty)?;
    let xz_factor = float(v, "xz_factor", ty)?;
    let y_factor = float(v, "y_factor", ty)?;
    let smear = float(v, "smear_scale_multiplier", ty)?;
    let (xz_scale, y_scale) = (f64::from(xz_scale), f64::from(y_scale));
    let xz_multiplier = 684.412 * xz_scale;
    let y_multiplier = 684.412 * y_scale;
    let mut random = b.state.named_random("minecraft:terrain");
    let set = create_fbm_set(
        &mut random,
        y_multiplier,
        f64::from(smear),
        f64::from(y_factor),
    )
    .ok_or_else(|| DataError::invalid("old_blended_noise: bad octaves"))?;
    let mut noise = |stack, xz: f64, y: f64| {
        b.add(Node::Noise {
            noise: NoiseRef(Arc::new(stack)),
            xz_scale: xz,
            y_scale: y,
            shifts: [None; 3],
        })
        .id
    };
    let low = noise(set.min_limit, xz_multiplier, y_multiplier);
    let high = noise(set.max_limit, xz_multiplier, y_multiplier);
    let main = noise(
        set.main,
        xz_multiplier / f64::from(xz_factor),
        y_multiplier / f64::from(y_factor),
    );
    let shifted = b.add(Node::ConstAdd(main, 0.5)).id;
    let choice = b.add(Node::Clamp(shifted, 0.0, 1.0)).id;
    Ok(Node::Lerp(choice, low, high))
}
