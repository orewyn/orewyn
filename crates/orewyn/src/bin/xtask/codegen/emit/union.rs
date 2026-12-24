//! Tagged unions: a tag value selects the variant that follows.

use std::fmt::Write as _;

use super::fields::{decode_fields, encode_fields, field_defs, fields_strategy, strategy_impl};
use super::{camel, doc, panic_free_unsupported, tag_literal, tag_to_i64};
use crate::codegen::schema::{Fallback, Field, Variant};
use crate::codegen::ty::{Prim, Ty};

/// One union being emitted.
pub(super) struct Union<'a> {
    pub name: &'a str,
    pub doc: Option<&'a str>,
    pub tag: &'a Ty,
    pub variants: &'a [Variant],
    pub fallback: Option<&'a Fallback>,
}

impl Union<'_> {
    pub fn emit(&self, out: &mut String) {
        self.definition(out);
        let _ = writeln!(out, "impl TaggedUnion for {} {{", self.name);
        self.write_tag(out);
        self.write_body(out);
        let _ = writeln!(
            out,
            "fn read_tag(input: &mut &[u8]) -> DecodeResult<i64> {{\n let tag = <{}>::decode(input)?;\n Ok({})\n }}\n",
            self.tag.rust(),
            tag_to_i64(self.tag, "tag")
        );
        self.read_body(out);
        out.push_str("}\n\n");
        self.codec(out);
        self.by_name(out);
        self.strategy(out);
    }

    /// `from_name`: the variant with no fields that has this schema name.
    fn by_name(&self, out: &mut String) {
        let plain: Vec<_> = self
            .variants
            .iter()
            .filter(|v| v.fields.is_empty())
            .collect();
        if plain.is_empty() {
            return;
        }
        let _ = writeln!(
            out,
            "impl {} {{
/// The variant with this name in the schema, if it has no fields.
#[must_use]
pub fn from_name(name: &str) -> Option<Self> {{
 match name {{",
            self.name
        );
        for v in plain {
            let _ = writeln!(out, "\"{}\" => Some(Self::{}),", v.name, camel(&v.name));
        }
        out.push_str("_ => None,\n}\n}\n}\n\n");
    }

    fn definition(&self, out: &mut String) {
        doc(out, self.doc, &format!("The `{}` union.", self.name));
        let _ = writeln!(
            out,
            "#[derive(Debug, Clone, PartialEq)]\n#[non_exhaustive]\npub enum {} {{",
            self.name
        );
        for v in self.variants {
            doc(
                out,
                v.doc.as_deref(),
                &format!("`{}` (tag {})", v.name, v.id),
            );
            if v.fields.is_empty() {
                let _ = writeln!(out, "{},", camel(&v.name));
            } else {
                let _ = writeln!(out, "{} {{", camel(&v.name));
                field_defs(out, &v.fields, false);
                out.push_str("},\n");
            }
        }
        if let Some(f) = self.fallback {
            doc(
                out,
                f.doc.as_deref(),
                &format!("Any other tag, kept in `{}`.", f.tag_field),
            );
            let _ = writeln!(
                out,
                "{} {{\n/// The tag value.\n{}: {},",
                camel(&f.name),
                f.tag_field,
                self.tag.rust()
            );
            field_defs(out, &f.fields, false);
            out.push_str("},\n");
        }
        out.push_str("}\n\n");
    }

    fn write_tag(&self, out: &mut String) {
        out.push_str("fn write_tag(&self, out: &mut Vec<u8>) {\n match self {\n");
        for v in self.variants {
            let _ = writeln!(
                out,
                "Self::{} {{ .. }} => {}.encode(out),",
                camel(&v.name),
                tag_literal(self.tag, v.id)
            );
        }
        if let Some(f) = self.fallback {
            let _ = writeln!(
                out,
                "Self::{} {{ {1}, .. }} => {1}.encode(out),",
                camel(&f.name),
                f.tag_field
            );
        }
        out.push_str("}\n}\n\n");
    }

    fn write_body(&self, out: &mut String) {
        out.push_str("fn write_body(&self, out: &mut Vec<u8>) {\n match self {\n");
        for v in self.variants {
            let _ = writeln!(out, "{} => {{", pattern(&camel(&v.name), &v.fields, false));
            encode_fields(out, &v.fields, "");
            out.push_str("}\n");
        }
        if let Some(f) = self.fallback {
            let _ = writeln!(out, "{} => {{", pattern(&camel(&f.name), &f.fields, true));
            encode_fields(out, &f.fields, "");
            out.push_str("}\n");
        }
        out.push_str("}\n}\n\n");
    }

    fn read_body(&self, out: &mut String) {
        out.push_str(
            "fn read_body(tag: i64, input: &mut &[u8]) -> DecodeResult<Self> {\n match tag {\n",
        );
        for v in self.variants {
            if v.fields.is_empty() {
                let _ = writeln!(out, "{} => Ok(Self::{}),", v.id, camel(&v.name));
            } else {
                let _ = writeln!(out, "{} => Ok(Self::{} {{", v.id, camel(&v.name));
                decode_fields(out, &v.fields);
                out.push_str("}),\n");
            }
        }
        if let Some(f) = self.fallback {
            let _ = writeln!(
                out,
                "_ => Ok(Self::{} {{\n{}: {},",
                camel(&f.name),
                f.tag_field,
                tag_from_i64(self.tag)
            );
            decode_fields(out, &f.fields);
            out.push_str("}),\n");
        } else {
            let _ = writeln!(
                out,
                "other => Err(DecodeError::invalid(\"{}\", other)),",
                self.name
            );
        }
        out.push_str("}\n}\n");
    }

    fn codec(&self, out: &mut String) {
        let name = self.name;
        let _ = writeln!(
            out,
            "impl Encode for {name} {{\n fn encode(&self, out: &mut Vec<u8>) {{\n self.write_tag(out);\n self.write_body(out);\n }}\n}}\n"
        );
        let _ = writeln!(
            out,
            "impl Decode for {name} {{\n fn decode(input: &mut &[u8]) -> DecodeResult<Self> {{\n let tag = Self::read_tag(input)?;\n Self::read_body(tag, input).map_err(|e| e.within(\"{name}\"))\n }}\n}}\n"
        );
    }

    fn strategy(&self, out: &mut String) {
        let mut arms: Vec<String> = self
            .variants
            .iter()
            .map(|v| fields_strategy(&v.fields, &format!("Self::{}", camel(&v.name))))
            .collect();
        if let Some(f) = self.fallback {
            arms.push(self.fallback_strategy(f));
        }
        // Deep in a recursive type, only the first variant, to end the recursion.
        let body = format!(
            "if d >= arb::MAX_DEPTH {{ return {}; }}\nproptest::strategy::Union::new(vec![{}]).boxed()",
            arms.first().cloned().unwrap_or_default(),
            arms.join(", ")
        );
        strategy_impl(out, self.name, &body);
    }

    /// The fallback holds tags with no variant: use the first free tag above them.
    fn fallback_strategy(&self, f: &Fallback) -> String {
        let free = self
            .variants
            .iter()
            .map(|v| v.id)
            .max()
            .unwrap_or(0)
            .saturating_add(1);
        let placeholder = "__FallbackTag";
        let mut fields = vec![Field {
            name: f.tag_field.clone(),
            ty: Ty::Named(placeholder.to_owned()),
            doc: None,
        }];
        fields.extend(f.fields.iter().map(|x| Field {
            name: x.name.clone(),
            ty: x.ty.clone(),
            doc: None,
        }));
        fields_strategy(&fields, &format!("Self::{}", camel(&f.name))).replace(
            &format!("{placeholder}::strategy_at(d + 1)"),
            &format!("Just({})", tag_literal(self.tag, free)),
        )
    }
}

fn pattern(name: &str, fields: &[Field], rest: bool) -> String {
    let mut names: Vec<&str> = fields.iter().map(|f| f.name.as_str()).collect();
    if rest {
        names.push("..");
    }
    if names.is_empty() {
        format!("Self::{name}")
    } else {
        format!("Self::{name} {{ {} }}", names.join(", "))
    }
}

/// The expression that turns the `i64` variable `tag` back into the tag type.
fn tag_from_i64(tag: &Ty) -> String {
    let err = "map_err(|_| DecodeError::invalid(\"tag\", tag))?";
    match tag {
        Ty::Prim(Prim::VarInt) => format!("VarInt(i32::try_from(tag).{err})"),
        Ty::Named(n) => format!("{n}(i32::try_from(tag).{err})"),
        Ty::Prim(p) => format!("{}::try_from(tag).{err}", p.rust()),
        other => panic_free_unsupported(other),
    }
}
