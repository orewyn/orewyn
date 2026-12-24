//! Structs, enums and registry IDs.

use std::fmt::Write as _;

use super::fields::{
    decode_fields, decode_with_flags, encode_fields, field_defs, fields_strategy, flags_value,
    strategy_impl, uses_flags,
};
use super::{camel, doc, tag_literal, tag_to_i64};
use crate::codegen::schema::{Field, RawEnumValue};
use crate::codegen::ty::{Prim, Ty};

pub(super) fn emit_struct(
    out: &mut String,
    name: &str,
    doc_text: Option<&str>,
    fields: &[Field],
    default_doc: &str,
) {
    doc(out, doc_text, default_doc);
    out.push_str("#[derive(Debug, Clone, PartialEq)]\n");
    if fields.is_empty() {
        let _ = writeln!(out, "pub struct {name};\n");
    } else {
        let _ = writeln!(out, "pub struct {name} {{");
        field_defs(out, fields, true);
        out.push_str("}\n\n");
    }
    let out_name = if fields.is_empty() { "_out" } else { "out" };
    let _ = writeln!(
        out,
        "impl Encode for {name} {{\n    fn encode(&self, {out_name}: &mut Vec<u8>) {{"
    );
    encode_fields(out, fields, "self.");
    out.push_str("    }\n}\n\n");
    let input_name = if fields.is_empty() { "_input" } else { "input" };
    let _ = writeln!(
        out,
        "impl Decode for {name} {{\n    fn decode({input_name}: &mut &[u8]) -> DecodeResult<Self> {{"
    );
    if fields.is_empty() {
        out.push_str("Ok(Self)\n");
    } else if uses_flags(fields) {
        decode_with_flags(out, fields, "Self");
    } else {
        out.push_str("Ok(Self {\n");
        decode_fields(out, fields);
        out.push_str("})\n");
    }
    out.push_str("    }\n}\n\n");
    if let Some((
        Field {
            ty: Ty::Flags(Prim::U8),
            ..
        },
        rest,
    )) = fields.split_first()
    {
        emit_masked(out, name, rest);
    }
    strategy_impl(out, name, &fields_strategy(fields, "Self"));
}

/// `Masked` for a struct that starts with a one-byte `flags`, so a list can
/// share the byte.
fn emit_masked(out: &mut String, name: &str, rest: &[Field]) {
    out.push_str(
        "#[allow(unused_variables, reason = \"a struct of only flags reads no bytes\")]\n",
    );
    let _ = writeln!(
        out,
        "impl Masked for {name} {{\n    fn mask(&self) -> u8 {{"
    );
    flags_value(out, rest, "self.", "u8");
    out.push_str("flags\n    }\n\n    fn encode_body(&self, out: &mut Vec<u8>) {\n");
    encode_fields(out, rest, "self.");
    out.push_str(
        "    }\n\n    fn decode_body(flags: u8, input: &mut &[u8]) -> DecodeResult<Self> {\n",
    );
    decode_with_flags(out, rest, "Self");
    out.push_str("    }\n}\n\n");
}

pub(super) fn emit_enum(
    out: &mut String,
    name: &str,
    doc_text: Option<&str>,
    repr: &Ty,
    values: &[RawEnumValue],
) {
    doc(out, doc_text, &format!("The `{name}` enum."));
    out.push_str("#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]\n#[non_exhaustive]\n");
    let _ = writeln!(out, "pub enum {name} {{");
    for v in values {
        doc(
            out,
            v.doc.as_deref(),
            &format!("`{}` ({})", v.name, v.value),
        );
        let _ = writeln!(out, "{},", camel(&v.name));
    }
    out.push_str("}\n\n");
    let _ = writeln!(
        out,
        "impl Encode for {name} {{\n    fn encode(&self, out: &mut Vec<u8>) {{\n        match self {{"
    );
    for v in values {
        let _ = writeln!(
            out,
            "Self::{} => {}.encode(out),",
            camel(&v.name),
            tag_literal(repr, v.value)
        );
    }
    out.push_str("}\n    }\n}\n\n");
    let _ = writeln!(
        out,
        "impl Decode for {name} {{\n    fn decode(input: &mut &[u8]) -> DecodeResult<Self> {{\n        let tag = <{}>::decode(input)?;\n        match {} {{",
        repr.rust(),
        tag_to_i64(repr, "tag")
    );
    for v in values {
        let _ = writeln!(out, "{} => Ok(Self::{}),", v.value, camel(&v.name));
    }
    let _ = writeln!(
        out,
        "other => Err(DecodeError::invalid(\"{name}\", other)),"
    );
    out.push_str("}\n    }\n}\n\n");
    let arms: Vec<String> = values
        .iter()
        .map(|v| format!("Just(Self::{}).boxed()", camel(&v.name)))
        .collect();
    strategy_impl(
        out,
        name,
        &format!(
            "proptest::strategy::Union::new(vec![{}]).boxed()",
            arms.join(", ")
        ),
    );
}

pub(super) fn emit_registry_id(out: &mut String, name: &str, registry: &str) {
    let _ = write!(
        out,
        "/// An ID in the `{registry}` registry, sent as a VarInt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct {name}(pub i32);

impl Encode for {name} {{
    fn encode(&self, out: &mut Vec<u8>) {{
        VarInt(self.0).encode(out);
    }}
}}

impl Decode for {name} {{
    fn decode(input: &mut &[u8]) -> DecodeResult<Self> {{
        VarInt::decode(input).map(|v| Self(v.0))
    }}
}}

"
    );
    strategy_impl(out, name, "any::<i32>().prop_map(Self).boxed()");
}
