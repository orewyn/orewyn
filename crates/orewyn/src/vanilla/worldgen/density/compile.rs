//! `compileSampler`: turns a density function JSON into a [`Sampler`].

use crate::vanilla::worldgen::math::java;
use std::collections::BTreeMap;
use std::sync::Arc;

use serde_json::Value;

use super::compile_more as more;
use super::compile_ops::{binary, noise, shift, unary_op};
use super::end;
use super::gradient::Gradient;
use super::graph::Graph;
use super::node::{Blend, Id, Node};
use super::sampler::Sampler;
use super::spline::Spline;
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::state::RandomState;

/// A compiled function, and its value if it is a literal `ConstantFunction`.
///
/// Vanilla picks the constant variants of an operator only when a child is a literal
/// constant, not when it is a reference to a function that happens to be constant.
#[derive(Clone, Copy)]
pub(super) struct Compiled {
    pub(super) id: Id,
    pub(super) literal: Option<f32>,
}

/// Compiles into one graph.
pub(super) struct Builder<'s> {
    pub(super) state: &'s RandomState,
    pub(super) graph: Graph,
    named: BTreeMap<String, Id>,
}

/// Compiles the density function `value` (a number, a reference, or an object with a `type`).
///
/// # Errors
/// When the JSON is malformed, names a missing file, or uses a function type that is not
/// ported yet.
pub fn compile(state: &RandomState, value: &Value) -> Result<Sampler, DataError> {
    let [sampler] = compile_all(state, [value])?;
    Ok(sampler)
}

/// Compiles several functions into one graph, so that they share their common parts.
///
/// # Errors
/// As [`compile`].
pub fn compile_all<const N: usize>(
    state: &RandomState,
    values: [&Value; N],
) -> Result<[Sampler; N], DataError> {
    let mut builder = Builder {
        state,
        graph: Graph::default(),
        named: BTreeMap::new(),
    };
    let mut roots = [0; N];
    for (root, value) in roots.iter_mut().zip(values) {
        *root = builder.node(value)?.id;
    }
    let graph = Arc::new(builder.graph);
    Ok(roots.map(|root| Sampler {
        graph: Arc::clone(&graph),
        root,
    }))
}

impl Builder<'_> {
    pub(super) fn add(&mut self, node: Node) -> Compiled {
        Compiled {
            id: self.graph.add(node),
            literal: None,
        }
    }

    fn constant(&mut self, c: f32) -> Compiled {
        Compiled {
            literal: Some(c),
            ..self.add(Node::Constant(c))
        }
    }

    pub(super) fn child(
        &mut self,
        v: &Value,
        key: &str,
        what: &str,
    ) -> Result<Compiled, DataError> {
        let c = v
            .get(key)
            .ok_or_else(|| DataError::invalid(format!("{what}: missing `{key}`")))?;
        self.node(c)
    }

    pub(super) fn node(&mut self, value: &Value) -> Result<Compiled, DataError> {
        match value {
            Value::Number(n) => Ok(self.constant(n.as_f64().map_or(0.0, java::d2f))),
            // A reference is a HolderHolder, not a ConstantFunction: no literal.
            Value::String(name) => {
                if let Some(&id) = self.named.get(name) {
                    return Ok(Compiled { id, literal: None });
                }
                let json = self.state.data().read("density_function", name)?;
                let id = self.node(&json)?.id;
                self.named.insert(name.clone(), id);
                Ok(Compiled { id, literal: None })
            }
            Value::Object(_) => typed(self, value),
            _ => Err(DataError::invalid(
                "a density function must be a number, a name or an object",
            )),
        }
    }
}

pub(super) fn float(v: &Value, key: &str, what: &str) -> Result<f32, DataError> {
    v.get(key)
        .and_then(Value::as_f64)
        .map(java::d2f)
        .ok_or_else(|| DataError::invalid(format!("{what}: missing number `{key}`")))
}

fn typed(b: &mut Builder, v: &Value) -> Result<Compiled, DataError> {
    let ty = v
        .get("type")
        .and_then(Value::as_str)
        .ok_or_else(|| DataError::invalid("density function without `type`"))?;
    let ty = ty.strip_prefix("minecraft:").unwrap_or(ty);
    let node = match ty {
        "constant" => return Ok(b.constant(float(v, "value", ty)?)),
        "blend_alpha" if b.state.blends() => Node::Blend(Blend::Alpha),
        "blend_offset" if b.state.blends() => Node::Blend(Blend::Offset),
        "blend_density" if b.state.blends() => {
            Node::Blend(Blend::Density(b.child(v, "input", ty)?.id))
        }
        // In a world without old chunks the blend functions are their fallbacks. The
        // beardifier is added after sampling.
        "blend_alpha" => Node::Constant(1.0),
        "blend_offset" | "beardifier" => Node::Constant(0.0),
        "gradient" => Node::Gradient(Gradient::parse(v, b.state.anchors())?),
        "spline" => {
            let spline = v
                .get("spline")
                .ok_or_else(|| DataError::invalid("spline function without `spline`"))?;
            match Spline::parse(b, spline)? {
                Ok(spline) => Node::Spline(spline),
                Err(constant) => Node::Constant(constant),
            }
        }
        "cache" | "blend_density" => {
            let id = b.child(v, "input", ty)?.id;
            return Ok(Compiled { id, literal: None });
        }
        "noise" => noise(b, v)?,
        "shift_a" | "shift_b" | "shift" => shift(b, v, ty)?,
        "add" | "sub" | "mul" | "div" | "min" | "max" => binary(b, v, ty)?,
        "abs" | "square" | "cube" | "sqrt" | "half_negative" | "quarter_negative"
        | "reciprocal" | "negate" | "squeeze" | "sign" => {
            Node::Unary(unary_op(ty), b.child(v, "input", ty)?.id)
        }
        "clamp" => {
            let input = b.child(v, "input", ty)?.id;
            Node::Clamp(input, float(v, "min", ty)?, float(v, "max", ty)?)
        }
        "range_choice" => Node::RangeChoice {
            input: b.child(v, "input", ty)?.id,
            min: float(v, "min_inclusive", ty)?,
            max: float(v, "max_exclusive", ty)?,
            inside: b.child(v, "when_in_range", ty)?.id,
            outside: b.child(v, "when_out_of_range", ty)?.id,
        },
        "lerp" => Node::Lerp(
            b.child(v, "alpha", ty)?.id,
            b.child(v, "first", ty)?.id,
            b.child(v, "second", ty)?.id,
        ),
        "interval_select" => more::interval_select(b, v)?,
        "find_top_surface" => more::find_top_surface(b, v)?,
        "upscale" => more::upscale(b, v)?,
        "end_outer_islands" => end::end_outer_islands(b.state),
        "distance_to_point" => end::distance_to_point(v)?,
        "slice" => end::slice(b, v)?,
        "old_blended_noise" => more::old_blended_noise(b, v)?,
        other => {
            return Err(DataError::invalid(format!(
                "density function type `{other}` is not ported yet"
            )));
        }
    };
    Ok(b.add(node))
}
