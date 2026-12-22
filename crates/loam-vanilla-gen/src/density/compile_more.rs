//! `compileSampler` for the composite function types: `interval_select`, `find_top_surface`,
//! `upscale` and `old_blended_noise`.

use std::sync::Arc;

use serde_json::Value;

use super::compile::{child, float};
use super::misc::{FindTop, IntervalSelect};
use super::sampler::Sampler;
use super::upscale::{Axis, Upscale};
use crate::data::DataError;
use crate::noise::create_fbm_set;
use crate::random::PositionalFactory;
use crate::state::RandomState;

pub(super) fn interval_select(state: &RandomState, v: &Value) -> Result<Sampler, DataError> {
    let ty = "interval_select";
    let input = child(state, v, "input", ty)?.sampler;
    let thresholds = v
        .get("thresholds")
        .and_then(Value::as_array)
        .ok_or_else(|| DataError::invalid("interval_select: missing `thresholds`"))?
        .iter()
        .map(|t| {
            t.as_f64()
                .map(|f| f as f32)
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
        .map(|f| super::compile::node_sampler(state, f))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Sampler::IntervalSelect(Box::new(IntervalSelect {
        input,
        thresholds,
        samplers,
    })))
}

pub(super) fn find_top_surface(state: &RandomState, v: &Value) -> Result<Sampler, DataError> {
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
        density: child(state, v, "density", ty)?.sampler,
        upper_bound: child(state, v, "upper_bound", ty)?.sampler,
        lower_bound: int("lower_bound")?,
        cell_height,
    };
    Ok(Sampler::SliceY(
        Box::new(Sampler::FindTop(Box::new(top))),
        0,
    ))
}

pub(super) fn upscale(state: &RandomState, v: &Value) -> Result<Sampler, DataError> {
    let ty = "upscale";
    let input = child(state, v, "input", ty)?.sampler;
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
    Ok(Sampler::Upscale(Box::new(Upscale { input, axes })))
}

/// `BlendedNoise.compileSampler`: two limit noises blended by a third.
pub(super) fn old_blended_noise(state: &RandomState, v: &Value) -> Result<Sampler, DataError> {
    let ty = "old_blended_noise";
    let xz_scale = float(v, "xz_scale", ty)?;
    let y_scale = float(v, "y_scale", ty)?;
    let xz_factor = float(v, "xz_factor", ty)?;
    let y_factor = float(v, "y_factor", ty)?;
    let smear = float(v, "smear_scale_multiplier", ty)?;
    let (xz_scale, y_scale) = (f64::from(xz_scale), f64::from(y_scale));
    let xz_multiplier = 684.412 * xz_scale;
    let y_multiplier = 684.412 * y_scale;
    let mut random = state.random().with_hash_of("minecraft:terrain");
    let set = create_fbm_set(
        &mut random,
        y_multiplier,
        f64::from(smear),
        f64::from(y_factor),
    )
    .ok_or_else(|| DataError::invalid("old_blended_noise: bad octaves"))?;
    let noise = |stack, xz: f64, y: f64| Sampler::Noise {
        noise: Arc::new(stack),
        xz_scale: xz,
        y_scale: y,
        shifts: [None, None, None],
    };
    let low = noise(set.min_limit, xz_multiplier, y_multiplier);
    let high = noise(set.max_limit, xz_multiplier, y_multiplier);
    let main = noise(
        set.main,
        xz_multiplier / f64::from(xz_factor),
        y_multiplier / f64::from(y_factor),
    );
    let choice = Sampler::Clamp(Box::new(Sampler::ConstAdd(Box::new(main), 0.5)), 0.0, 1.0);
    Ok(Sampler::Lerp(
        Box::new(choice),
        Box::new(low),
        Box::new(high),
    ))
}

/// `shift`, `shift_a` and `shift_b`.
pub(super) fn shift(state: &RandomState, v: &Value, ty: &str) -> Result<Sampler, DataError> {
    let name = v
        .get("noise")
        .and_then(Value::as_str)
        .ok_or_else(|| DataError::invalid("shift function without `noise`"))?;
    let noise = state.noise(name)?;
    if ty == "shift_b" {
        return Ok(Sampler::ShiftB(noise));
    }
    let y_scale = if ty == "shift" { 0.25 } else { 0.0 };
    let plain = Sampler::Noise {
        noise,
        xz_scale: 0.25,
        y_scale,
        shifts: [None, None, None],
    };
    Ok(Sampler::ConstMul(Box::new(plain), 4.0))
}
