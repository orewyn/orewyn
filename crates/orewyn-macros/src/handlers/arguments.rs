//! The arguments of a command pattern, as the macro reads them.

use syn::{Error, LitStr, Result};

pub(super) struct Argument {
    pub(super) name: String,
    pub(super) kind: &'static str,
    /// Written `[name:kind]`.
    pub(super) optional: bool,
}

/// The marker for a kind of the command grammar.
fn marker(kind: &str) -> Option<&'static str> {
    Some(match kind {
        "word" | "text" | "item" | "block" | "world" | "block_predicate" | "structure"
        | "biome" | "poi" | "swizzle" | "id" | "uuid" | "string" | "component" | "nbt"
        | "nbt_tag" | "nbt_path" | "item_predicate" | "slot" | "slots" | "particle" | "message" => {
            "Str"
        }
        "block_pos" => "BlockPos",
        "rotation" => "Rotation",
        "vec2" => "Vec2",
        "column_pos" => "Column",
        "int_range" | "float_range" => "Range",
        "bool" => "Bool",
        "player" => "Player",
        "players" => "Players",
        "position" => "Position",
        "int" => "Int",
        "decimal" | "angle" => "Decimal",
        "duration" => "Duration",
        "entity" => "Entity",
        "entities" => "Entities",
        "offline_player" => "Profile",
        "score_holder" => "Holder",
        "score_holders" => "Holders",
        k if k.starts_with("int(") => "Int",
        k if k.starts_with("decimal(") => "Decimal",
        k if k.starts_with("resource(") || k.starts_with("resource_or_tag(") => "Str",
        k if k.contains('|') => "Str",
        _ => return None,
    })
}

/// The `<name:kind>` and `[name:kind]` parts of a pattern. The instance checks
/// the rest of the grammar when it reads the package.
pub(super) fn arguments(pattern: &LitStr) -> Result<Vec<Argument>> {
    let value = pattern.value();
    let fail = |m: String| Error::new(pattern.span(), m);
    if value
        .split_whitespace()
        .next()
        .is_none_or(|w| w.starts_with(['<', '[']))
    {
        return Err(fail("a command pattern starts with its name".to_owned()));
    }
    value
        .split_whitespace()
        .filter(|w| w.starts_with(['<', '[']))
        .map(|w| {
            let required = w.strip_prefix('<').and_then(|w| w.strip_suffix('>'));
            let optional = w.strip_prefix('[').and_then(|w| w.strip_suffix(']'));
            required
                .or(optional)
                .and_then(|a| a.split_once(':'))
                .and_then(|(name, kind)| {
                    Some(Argument {
                        name: name.to_owned(),
                        kind: marker(kind)?,
                        optional: optional.is_some(),
                    })
                })
                .ok_or_else(|| fail(format!("`{w}` is not `<name:kind>`")))
        })
        .collect()
}
