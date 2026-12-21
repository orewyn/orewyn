//! `compileSampler`: turns a density function JSON into a [`Sampler`].

use serde_json::Value;

use super::compile_more as more;
use super::gradient::Gradient;
use super::sampler::{Binary, Sampler, Unary};
use super::spline::Spline;
use crate::data::DataError;
use crate::state::RandomState;

/// A compiled function, and its value if it is a literal `ConstantFunction`.
///
/// Vanilla picks the constant variants of an operator only when a child is a literal
/// constant, not when it is a reference to a function that happens to be constant.
pub(super) struct Compiled {
    pub(super) sampler: Sampler,
    pub(super) literal: Option<f32>,
}

impl Compiled {
    pub(super) fn of(sampler: Sampler) -> Self {
        Self {
            sampler,
            literal: None,
        }
    }
}

/// Compiles the density function `value` (a number, a reference, or an object with a `type`).
///
/// # Errors
/// When the JSON is malformed, names a missing file, or uses a function type that is not
/// ported yet.
pub fn compile(state: &RandomState, value: &Value) -> Result<Sampler, DataError> {
    node_sampler(state, value)
}

/// The sampler of a density function node.
pub(super) fn node_sampler(state: &RandomState, value: &Value) -> Result<Sampler, DataError> {
    Ok(node(state, value)?.sampler)
}

pub(super) fn float(v: &Value, key: &str, what: &str) -> Result<f32, DataError> {
    v.get(key)
        .and_then(Value::as_f64)
        .map(|f| f as f32)
        .ok_or_else(|| DataError::invalid(format!("{what}: missing number `{key}`")))
}

pub(super) fn child(
    state: &RandomState,
    v: &Value,
    key: &str,
    what: &str,
) -> Result<Compiled, DataError> {
    let c = v
        .get(key)
        .ok_or_else(|| DataError::invalid(format!("{what}: missing `{key}`")))?;
    node(state, c)
}

fn node(state: &RandomState, value: &Value) -> Result<Compiled, DataError> {
    match value {
        Value::Number(n) => {
            let c = n.as_f64().map_or(0.0, |f| f as f32);
            Ok(Compiled {
                sampler: Sampler::Constant(c),
                literal: Some(c),
            })
        }
        Value::String(id) => {
            let json = state.data().read("density_function", id)?;
            let mut compiled = node(state, &json)?;
            compiled.literal = None; // A reference is a HolderHolder, not a ConstantFunction.
            Ok(compiled)
        }
        Value::Object(_) => typed(state, value),
        _ => Err(DataError::invalid(
            "a density function must be a number, a name or an object",
        )),
    }
}

fn typed(state: &RandomState, v: &Value) -> Result<Compiled, DataError> {
    let ty = v
        .get("type")
        .and_then(Value::as_str)
        .ok_or_else(|| DataError::invalid("density function without `type`"))?;
    let ty = ty.strip_prefix("minecraft:").unwrap_or(ty);
    let boxed = |c: Compiled| Box::new(c.sampler);
    Ok(match ty {
        "constant" => {
            let c = float(v, "value", ty)?;
            Compiled {
                sampler: Sampler::Constant(c),
                literal: Some(c),
            }
        }
        // Without a blender (new chunks), the blend functions are their fallbacks, and the
        // beardifier, which structures fill in 0.1.5, is 0.
        "blend_alpha" => Compiled::of(Sampler::Constant(1.0)),
        "blend_offset" | "beardifier" => Compiled::of(Sampler::Constant(0.0)),
        "gradient" => Compiled::of(Sampler::Gradient(Gradient::parse(v, state.anchors())?)),
        "spline" => {
            let spline = v
                .get("spline")
                .ok_or_else(|| DataError::invalid("spline function without `spline`"))?;
            Compiled::of(match Spline::parse(state, spline)? {
                Spline::Constant(c) => Sampler::Constant(c),
                multi @ Spline::Multipoint { .. } => Sampler::Spline(Box::new(multi)),
            })
        }
        "cache" | "blend_density" => Compiled::of(child(state, v, "input", ty)?.sampler),
        "noise" => Compiled::of(noise(state, v)?),
        "shift_a" | "shift_b" | "shift" => Compiled::of(shift(state, v, ty)?),
        "add" | "sub" | "mul" | "div" | "min" | "max" => Compiled::of(binary(state, v, ty)?),
        "abs" | "square" | "cube" | "sqrt" | "half_negative" | "quarter_negative"
        | "reciprocal" | "negate" | "squeeze" | "sign" => {
            let op = unary_op(ty);
            Compiled::of(Sampler::Unary(op, boxed(child(state, v, "input", ty)?)))
        }
        "clamp" => {
            let input = boxed(child(state, v, "input", ty)?);
            Compiled::of(Sampler::Clamp(
                input,
                float(v, "min", ty)?,
                float(v, "max", ty)?,
            ))
        }
        "range_choice" => Compiled::of(Sampler::RangeChoice {
            input: boxed(child(state, v, "input", ty)?),
            min: float(v, "min_inclusive", ty)?,
            max: float(v, "max_exclusive", ty)?,
            inside: boxed(child(state, v, "when_in_range", ty)?),
            outside: boxed(child(state, v, "when_out_of_range", ty)?),
        }),
        "lerp" => Compiled::of(Sampler::Lerp(
            boxed(child(state, v, "alpha", ty)?),
            boxed(child(state, v, "first", ty)?),
            boxed(child(state, v, "second", ty)?),
        )),
        "interval_select" => Compiled::of(more::interval_select(state, v)?),
        "find_top_surface" => Compiled::of(more::find_top_surface(state, v)?),
        "upscale" => Compiled::of(more::upscale(state, v)?),
        "old_blended_noise" => Compiled::of(more::old_blended_noise(state, v)?),
        other => {
            return Err(DataError::invalid(format!(
                "density function type `{other}` is not ported yet"
            )));
        }
    })
}

fn unary_op(ty: &str) -> Unary {
    match ty {
        "abs" => Unary::Abs,
        "square" => Unary::Square,
        "cube" => Unary::Cube,
        "sqrt" => Unary::Sqrt,
        "half_negative" => Unary::HalfNegative,
        "quarter_negative" => Unary::QuarterNegative,
        "reciprocal" => Unary::Reciprocal,
        "negate" => Unary::Negate,
        "squeeze" => Unary::Squeeze,
        _ => Unary::Sign,
    }
}

fn noise(state: &RandomState, v: &Value) -> Result<Sampler, DataError> {
    let name = v
        .get("noise")
        .and_then(Value::as_str)
        .ok_or_else(|| DataError::invalid("noise function without `noise`"))?;
    let noise = state.noise(name)?;
    let scale = |key: &str| {
        v.get(key)
            .and_then(Value::as_f64)
            .ok_or_else(|| DataError::invalid(format!("noise: missing `{key}`")))
    };
    let mut shifts: [Option<Box<Sampler>>; 3] = [None, None, None];
    for (slot, key) in shifts.iter_mut().zip(["shift_x", "shift_y", "shift_z"]) {
        // Vanilla compares with the `zero` function; a shift that is exactly the constant 0 is absent.
        if let Some(s) = v.get(key) {
            let compiled = node(state, s)?;
            let is_zero = compiled.literal.is_some_and(|c| c == 0.0)
                || matches!(s, Value::String(id) if id == "minecraft:zero" || id == "zero");
            if !is_zero {
                *slot = Some(Box::new(compiled.sampler));
            }
        }
    }
    Ok(Sampler::Noise {
        noise,
        xz_scale: scale("xz_scale")?,
        y_scale: scale("y_scale")?,
        shifts,
    })
}

fn shift(state: &RandomState, v: &Value, ty: &str) -> Result<Sampler, DataError> {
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

fn binary(state: &RandomState, v: &Value, ty: &str) -> Result<Sampler, DataError> {
    let left = child(state, v, "left", ty)?;
    let right = child(state, v, "right", ty)?;
    let (lc, rc) = (left.literal, right.literal);
    let (l, r) = (Box::new(left.sampler), Box::new(right.sampler));
    Ok(match (ty, lc, rc) {
        ("add", Some(c), _) => Sampler::ConstAdd(r, c),
        ("add", _, Some(c)) => Sampler::ConstAdd(l, c),
        ("sub", Some(c), _) => Sampler::ConstSub(c, r),
        ("sub", _, Some(c)) => Sampler::ConstAdd(l, -c),
        ("mul", Some(c), _) => Sampler::ConstMul(r, c),
        ("mul", _, Some(c)) => Sampler::ConstMul(l, c),
        ("div", Some(c), _) => Sampler::ConstDiv(c, r),
        ("div", _, Some(c)) => Sampler::ConstMul(l, 1.0 / c),
        ("min", Some(c), _) => Sampler::ConstMin(r, c),
        ("min", _, Some(c)) => Sampler::ConstMin(l, c),
        ("max", Some(c), _) => Sampler::ConstMax(r, c),
        ("max", _, Some(c)) => Sampler::ConstMax(l, c),
        ("add", ..) => Sampler::Binary(Binary::Add, l, r),
        ("sub", ..) => Sampler::Binary(Binary::Sub, l, r),
        ("mul", ..) => Sampler::Binary(Binary::Mul, l, r),
        ("div", ..) => Sampler::Binary(Binary::Div, l, r),
        ("min", ..) => Sampler::Binary(Binary::Min, l, r),
        _ => Sampler::Binary(Binary::Max, l, r),
    })
}
