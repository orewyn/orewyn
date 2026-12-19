//! Fields: definitions, encode and decode lines, and strategies.

use std::fmt::Write as _;

use super::doc;
use crate::codegen::schema::Field;
use crate::codegen::ty::Ty;

/// Whether the field has a Rust field: `flags` bytes are computed instead.
fn has_rust_field(f: &Field) -> bool {
    !matches!(f.ty, Ty::Flags)
}

/// Whether any field is a `flags` byte, which needs the let-binding decode.
pub(super) fn uses_flags(fields: &[Field]) -> bool {
    fields.iter().any(|f| matches!(f.ty, Ty::Flags))
}

pub(super) fn field_defs(out: &mut String, fields: &[Field], public: bool) {
    for f in fields.iter().filter(|f| has_rust_field(f)) {
        doc(out, f.doc.as_deref(), &format!("The `{}` field.", f.name));
        let vis = if public { "pub " } else { "" };
        let _ = writeln!(out, "{vis}{}: {},", f.name, f.ty.rust());
    }
}

pub(super) fn encode_fields(out: &mut String, fields: &[Field], prefix: &str) {
    for (i, f) in fields.iter().enumerate() {
        match &f.ty {
            Ty::Flags => {
                out.push_str("let mut flags = 0u8;\n");
                for g in fields
                    .iter()
                    .skip(i + 1)
                    .take_while(|g| !matches!(g.ty, Ty::Flags))
                {
                    match g.ty {
                        Ty::Flag(m) => {
                            let _ = writeln!(out, "if {prefix}{} {{ flags |= {m}; }}", g.name);
                        }
                        Ty::IfFlag(_, m) => {
                            let _ = writeln!(
                                out,
                                "if {prefix}{}.is_some() {{ flags |= {m}; }}",
                                g.name
                            );
                        }
                        _ => {}
                    }
                }
                out.push_str("flags.encode(out);\n");
            }
            Ty::Flag(_) => {}
            Ty::IfFlag(..) => {
                let _ = writeln!(
                    out,
                    "if let Some(v) = &{prefix}{} {{ v.encode(out); }}",
                    f.name
                );
            }
            _ => {
                let _ = writeln!(out, "{prefix}{}.encode(out);", f.name);
            }
        }
    }
}

/// The body of a decode that binds each field in turn, for fields with
/// `flags`: ends with `Ok(ctor { .. })`.
pub(super) fn decode_with_flags(out: &mut String, fields: &[Field], ctor: &str) {
    for f in fields {
        let within = format!(".map_err(|e| e.within(\"{}\"))?", f.name);
        let _ = match &f.ty {
            Ty::Flags => writeln!(out, "let flags = u8::decode(input){within};"),
            Ty::Flag(m) => writeln!(out, "let {} = flags & {m} != 0;", f.name),
            Ty::IfFlag(_, m) => writeln!(
                out,
                "let {0} = if flags & {m} != 0 {{ Some(Decode::decode(input){within}) }} else {{ None }};",
                f.name
            ),
            _ => writeln!(out, "let {} = Decode::decode(input){within};", f.name),
        };
    }
    let names: Vec<&str> = fields
        .iter()
        .filter(|f| has_rust_field(f))
        .map(|f| f.name.as_str())
        .collect();
    let _ = writeln!(out, "Ok({ctor} {{ {} }})", names.join(", "));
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
    let fields: Vec<Field> = fields
        .iter()
        .filter(|f| has_rust_field(f))
        .cloned()
        .collect();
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
