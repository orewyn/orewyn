//! A type that the SDK and the instance both have is defined once, in `orewyn-shared`.
//!
//! Two enums of one name with the same variants, or two structs of one name with the
//! same fields and field types, that stand in two of the three crates are one type. The
//! types of the fields are compared as written, so two types that only share a name,
//! such as the two `Text`s, look equal: such a pair says so in its mark.
//!
//! An enum with `#[non_exhaustive]` and one without are two types: a plugin cannot
//! match the first whole, and the instance has to match the second whole.

use std::collections::BTreeMap;

use anyhow::{Context, Result};
use proc_macro2::Ident;
use quote::ToTokens;
use syn::visit::{self, Visit};
use syn::{Attribute, Fields, ItemEnum, ItemMod, ItemStruct};

use super::sources::Source;

/// The sources in which a type stands in one crate only.
const CRATES: [&str; 3] = [
    "crates/orewyn-sdk/src/",
    "crates/orewyn-model/src/",
    "crates/orewyn-shared/src/",
];

/// Starts the mark on the line above a type that has to stay twice:
/// `// twin type: why the two are not one`.
const MARK: &str = "// twin type: ";

/// Reports each type that another crate has already, and each mark without one.
pub(super) fn check(sources: &[Source], problems: &mut Vec<String>) -> Result<()> {
    let mut first_seen: BTreeMap<String, (&str, &str, usize)> = BTreeMap::new();
    for source in sources
        .iter()
        .filter(|s| s.is_hand_written() && !s.is_test())
    {
        let Source { path, text } = source;
        let Some(dir) = CRATES.into_iter().find(|dir| path.starts_with(dir)) else {
            continue;
        };
        let lines: Vec<&str> = text.lines().collect();
        let mut types = Types(Vec::new());
        types.visit_file(&syn::parse_file(text).with_context(|| format!("parsing {path}"))?);
        for t in types.0 {
            let above = t.line.checked_sub(2).and_then(|i| lines.get(i));
            let mark = above.and_then(|line| line.trim_start().strip_prefix(MARK));
            let twin = t.shape.as_ref().and_then(|shape| first_seen.get(shape));
            problems.extend(problem(path, &t, twin.filter(|first| first.0 != dir), mark));
            if let Some(shape) = t.shape {
                first_seen
                    .entry(shape)
                    .or_insert((dir, path.as_str(), t.line));
            }
        }
    }
    Ok(())
}

/// What is wrong with the type `t`, given the first one like it in another crate and the
/// text of its mark.
fn problem(
    path: &str,
    t: &Declared,
    twin: Option<&(&str, &str, usize)>,
    mark: Option<&str>,
) -> Option<String> {
    let Declared { name, line, .. } = t;
    match (twin, mark) {
        (Some((_, other, at)), None | Some("")) => Some(format!(
            "{path}:{line}: `{name}` is the type at {other}:{at}: define it once in \
             `orewyn-shared` and re-export it, or say why not on the line above, `{MARK}<reason>`"
        )),
        (None, Some(_)) => Some(format!(
            "{path}:{line}: `{name}` is the type of no other crate before it: remove its mark \
             `{MARK}`"
        )),
        _ => None,
    }
}

/// One enum or struct: its name, the line of its name, and what a twin of it would
/// share. A type with one variant or field, or with unnamed fields, has no shape.
struct Declared {
    name: String,
    line: usize,
    shape: Option<String>,
}

/// Finds the types of a file that are not only for tests.
struct Types(Vec<Declared>);

impl Types {
    fn add(&mut self, kind: &str, name: &Ident, parts: &[String]) {
        self.0.push(Declared {
            name: name.to_string(),
            line: name.span().start().line,
            shape: (parts.len() >= 2).then(|| format!("{kind} {name} {}", parts.join(","))),
        });
    }
}

/// Whether the item has `#[cfg(test)]`.
fn test_only(attrs: &[Attribute]) -> bool {
    attrs
        .iter()
        .any(|a| a.path().is_ident("cfg") && a.parse_args::<Ident>().is_ok_and(|i| i == "test"))
}

impl<'ast> Visit<'ast> for Types {
    fn visit_item_mod(&mut self, m: &'ast ItemMod) {
        if !test_only(&m.attrs) {
            visit::visit_item_mod(self, m);
        }
    }

    fn visit_item_enum(&mut self, e: &'ast ItemEnum) {
        if !test_only(&e.attrs) {
            let variants: Vec<String> = e.variants.iter().map(|v| v.ident.to_string()).collect();
            let grows = e.attrs.iter().any(|a| a.path().is_ident("non_exhaustive"));
            let kind = if grows { "growing enum" } else { "enum" };
            self.add(kind, &e.ident, &variants);
        }
    }

    fn visit_item_struct(&mut self, s: &'ast ItemStruct) {
        if test_only(&s.attrs) {
            return;
        }
        let fields: Vec<String> = match &s.fields {
            Fields::Named(named) => named
                .named
                .iter()
                .map(|f| {
                    let ty = f.ty.to_token_stream().to_string().replace(' ', "");
                    format!("{}:{ty}", f.ident.to_token_stream())
                })
                .collect(),
            Fields::Unnamed(_) | Fields::Unit => Vec::new(),
        };
        self.add("struct", &s.ident, &fields);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SDK: &str = "crates/orewyn-sdk/src/a.rs";
    const MODEL: &str = "crates/orewyn-model/src/a.rs";
    const ENUM: &str = "pub enum Who {\n    Everyone,\n    Nobody,\n}\n";
    const STRUCT: &str = "pub struct Score {\n    pub value: Option<i32>,\n    on: bool,\n}\n";

    /// The problems of these files.
    fn problems(files: &[(&str, &str)]) -> Vec<String> {
        let sources: Vec<Source> = files
            .iter()
            .map(|(path, text)| Source {
                path: (*path).to_owned(),
                text: (*text).to_owned(),
            })
            .collect();
        let mut problems = Vec::new();
        check(&sources, &mut problems).unwrap();
        problems
    }

    #[test]
    fn a_type_of_two_crates_is_a_problem() {
        for text in [ENUM, STRUCT] {
            let found = problems(&[(MODEL, text), (SDK, text)]);
            assert_eq!(found.len(), 1, "{found:?}");
            assert!(found[0].starts_with(&format!("{SDK}:1: ")), "{found:?}");
            assert!(found[0].contains(&format!("is the type at {MODEL}:1")));
        }
        let spaced = STRUCT.replace("Option<i32>", "Option < i32 >");
        assert_eq!(problems(&[(MODEL, STRUCT), (SDK, &spaced)]).len(), 1);
    }

    #[test]
    fn another_shape_the_same_crate_and_tests_are_no_twins() {
        let variants = ENUM.replace("Nobody", "OwnTeam");
        assert!(problems(&[(MODEL, ENUM), (SDK, &variants)]).is_empty());
        let fields = STRUCT.replace("bool", "u8");
        assert!(problems(&[(MODEL, STRUCT), (SDK, &fields)]).is_empty());
        let same_crate = "crates/orewyn-model/src/b.rs";
        assert!(problems(&[(MODEL, ENUM), (same_crate, ENUM)]).is_empty());
        let grows = format!("#[non_exhaustive]\n{ENUM}");
        assert!(problems(&[(MODEL, ENUM), (SDK, &grows)]).is_empty());
        assert_eq!(problems(&[(MODEL, &grows), (SDK, &grows)]).len(), 1);
        let one = "pub enum One {\n    Only,\n}\n";
        let tuple = "pub struct Pair(u8, u8);\n";
        for text in [one, tuple] {
            assert!(problems(&[(MODEL, text), (SDK, text)]).is_empty());
        }
        for other in ["crates/orewyn-sdk/src/tests.rs", "crates/orewyn/src/a.rs"] {
            assert!(problems(&[(MODEL, ENUM), (other, ENUM)]).is_empty());
        }
        let in_tests = format!("#[cfg(test)]\nmod tests {{\n{ENUM}}}\n");
        assert!(problems(&[(MODEL, ENUM), (SDK, &in_tests)]).is_empty());
    }

    #[test]
    fn a_mark_needs_a_reason_and_a_twin() {
        let with = |mark: &str| {
            let marked = format!("#[derive(Clone)]\n{mark}\n{ENUM}");
            problems(&[(MODEL, ENUM), (SDK, &marked)]).len()
        };
        assert_eq!(with("// twin type: the SDK adds a variant soon"), 0);
        assert_eq!(with("// twin type: "), 1);
        let alone = format!("// twin type: of nothing\n{ENUM}");
        let found = problems(&[(SDK, &alone)]);
        assert_eq!(found.len(), 1);
        assert!(found[0].contains("is the type of no other crate"));
    }
}
