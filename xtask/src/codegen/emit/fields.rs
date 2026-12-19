//! Fields: definitions, encode and decode lines, and strategies.

use std::fmt::Write as _;

use super::doc;
use crate::codegen::schema::Field;

pub(super) fn field_defs(out: &mut String, fields: &[Field], public: bool) {
    for f in fields {
        doc(out, f.doc.as_deref(), &format!("The `{}` field.", f.name));
        let vis = if public { "pub " } else { "" };
        let _ = writeln!(out, "{vis}{}: {},", f.name, f.ty.rust());
    }
}

pub(super) fn encode_fields(out: &mut String, fields: &[Field], prefix: &str) {
    for f in fields {
        let _ = writeln!(out, "{prefix}{}.encode(out);", f.name);
    }
}

pub(super) fn decode_fields(out: &mut String, fields: &[Field]) {
    for f in fields {
        let _ = writeln!(
            out,
            "{0}: Decode::decode(input).map_err(|e| e.within(\"{0}\"))?,",
            f.name
        );
    }
}

/// A strategy that builds `ctor` from the fields' strategies.
pub(super) fn fields_strategy(fields: &[Field], ctor: &str) -> String {
    if fields.is_empty() {
        return format!("Just({ctor}).boxed()");
    }
    // proptest implements Strategy for tuples of up to 12; nest groups of 8.
    let groups: Vec<&[Field]> = fields.chunks(8).collect();
    let strategies: Vec<String> = groups
        .iter()
        .map(|g| {
            format!(
                "({},)",
                g.iter()
                    .map(|f| f.ty.strategy())
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        })
        .collect();
    let patterns: Vec<String> = groups
        .iter()
        .map(|g| {
            format!(
                "({},)",
                g.iter()
                    .map(|f| f.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        })
        .collect();
    let names = fields
        .iter()
        .map(|f| f.name.as_str())
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        "({},).prop_map(|({},)| {ctor} {{ {names} }}).boxed()",
        strategies.join(", "),
        patterns.join(", ")
    )
}

pub(super) fn strategy_impl(out: &mut String, name: &str, body: &str) {
    let _ = write!(
        out,
        "#[cfg(feature = \"proptest\")]
impl {name} {{
    /// A proptest strategy for any value.
    pub fn strategy() -> BoxedStrategy<Self> {{
        Self::strategy_at(0)
    }}

    #[doc(hidden)]
    #[allow(unused_variables, reason = \"`d` is used only by types that nest\")]
    pub fn strategy_at(d: u32) -> BoxedStrategy<Self> {{
        {body}
    }}
}}

"
    );
}
