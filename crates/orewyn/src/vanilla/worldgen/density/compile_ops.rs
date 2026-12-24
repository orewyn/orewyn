//! `compileSampler` for the leaf and operator types: noises, shifts and the two operand
//! operators.

use serde_json::Value;

use super::compile::Builder;
use super::node::{Binary, Node, NoiseRef, Unary};
use crate::vanilla::worldgen::data::DataError;

pub(super) fn unary_op(ty: &str) -> Unary {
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

pub(super) fn noise(b: &mut Builder, v: &Value) -> Result<Node, DataError> {
    let name = v
        .get("noise")
        .and_then(Value::as_str)
        .ok_or_else(|| DataError::invalid("noise function without `noise`"))?;
    let noise = NoiseRef(b.state.density_noise(name)?);
    let scale = |key: &str| {
        v.get(key)
            .and_then(Value::as_f64)
            .ok_or_else(|| DataError::invalid(format!("noise: missing `{key}`")))
    };
    let mut shifts = [None; 3];
    for (slot, key) in shifts.iter_mut().zip(["shift_x", "shift_y", "shift_z"]) {
        // Vanilla compares with the `zero` function; a shift that is exactly the constant 0 is absent.
        if let Some(s) = v.get(key) {
            let compiled = b.node(s)?;
            let is_zero = compiled.literal.is_some_and(|c| c == 0.0)
                || matches!(s, Value::String(id) if id == "minecraft:zero" || id == "zero");
            if !is_zero {
                *slot = Some(compiled.id);
            }
        }
    }
    Ok(Node::Noise {
        noise,
        xz_scale: scale("xz_scale")?,
        y_scale: scale("y_scale")?,
        shifts,
    })
}

pub(super) fn shift(b: &mut Builder, v: &Value, ty: &str) -> Result<Node, DataError> {
    let name = v
        .get("noise")
        .and_then(Value::as_str)
        .ok_or_else(|| DataError::invalid("shift function without `noise`"))?;
    let noise = NoiseRef(b.state.density_noise(name)?);
    if ty == "shift_b" {
        return Ok(Node::ShiftB(noise));
    }
    let y_scale = if ty == "shift" { 0.25 } else { 0.0 };
    let plain = b.add(Node::Noise {
        noise,
        xz_scale: 0.25,
        y_scale,
        shifts: [None; 3],
    });
    Ok(Node::ConstMul(plain.id, 4.0))
}

pub(super) fn binary(b: &mut Builder, v: &Value, ty: &str) -> Result<Node, DataError> {
    let left = b.child(v, "left", ty)?;
    let right = b.child(v, "right", ty)?;
    let (l, r) = (left.id, right.id);
    Ok(match (ty, left.literal, right.literal) {
        ("add", Some(c), _) => Node::ConstAdd(r, c),
        ("add", _, Some(c)) => Node::ConstAdd(l, c),
        ("sub", Some(c), _) => Node::ConstSub(c, r),
        ("sub", _, Some(c)) => Node::ConstAdd(l, -c),
        ("mul", Some(c), _) => Node::ConstMul(r, c),
        ("mul", _, Some(c)) => Node::ConstMul(l, c),
        ("div", Some(c), _) => Node::ConstDiv(c, r),
        ("div", _, Some(c)) => Node::ConstMul(l, 1.0 / c),
        ("min", Some(c), _) => Node::ConstMin(r, c),
        ("min", _, Some(c)) => Node::ConstMin(l, c),
        ("max", Some(c), _) => Node::ConstMax(r, c),
        ("max", _, Some(c)) => Node::ConstMax(l, c),
        ("add", ..) => Node::Binary(Binary::Add, l, r),
        ("sub", ..) => Node::Binary(Binary::Sub, l, r),
        ("mul", ..) => Node::Binary(Binary::Mul, l, r),
        ("div", ..) => Node::Binary(Binary::Div, l, r),
        ("min", ..) => Node::Binary(Binary::Min, l, r),
        _ => Node::Binary(Binary::Max, l, r),
    })
}
