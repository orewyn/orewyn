//! Reads a syntax string.

use super::{ArgKind, Part, Syntax};

/// Why a syntax string is not one.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("`{part}` is not a word, `<name:kind>` or `<name:a|b>`: {reason}")]
pub struct SyntaxError {
    /// The part that is wrong.
    pub part: String,
    /// Why.
    pub reason: &'static str,
}

/// A word to type, or a choice. It may have capitals, as `friendlyFire` of vanilla's
/// `team modify`; it is matched as written.
fn is_word(s: &str) -> bool {
    !s.is_empty()
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
}

/// The name of an argument, which stays lower case.
fn is_name(s: &str) -> bool {
    is_word(s) && !s.bytes().any(|b| b.is_ascii_uppercase())
}

fn kind(text: &str) -> Result<ArgKind, &'static str> {
    Ok(match text {
        "word" => ArgKind::Word,
        "text" => ArgKind::Text,
        "bool" => ArgKind::Bool,
        "player" => ArgKind::Player,
        "players" => ArgKind::Players,
        "entity" => ArgKind::Entity,
        "entities" => ArgKind::Entities,
        "rotation" => ArgKind::Rotation,
        "position" => ArgKind::Position,
        "block_pos" => ArgKind::BlockPos,
        "block" => ArgKind::Block,
        "block_predicate" => ArgKind::BlockPredicate,
        "structure" => ArgKind::Structure,
        "poi" => ArgKind::Poi,
        "biome" => ArgKind::Biome,
        "decimal" => ArgKind::Decimal {
            min: f64::MIN,
            max: f64::MAX,
        },
        t if t.starts_with("decimal(") => {
            decimal_range(t).ok_or("the range is `decimal(min..max)`")?
        }
        "duration" => ArgKind::Duration,
        "angle" => ArgKind::Angle,
        "vec2" => ArgKind::Vec2,
        "column_pos" => ArgKind::ColumnPos,
        "swizzle" => ArgKind::Swizzle,
        "int_range" => ArgKind::IntRange,
        "float_range" => ArgKind::FloatRange,
        "id" => ArgKind::Id,
        "uuid" => ArgKind::Uuid,
        "string" => ArgKind::Quoted,
        "component" => ArgKind::Component,
        "nbt" => ArgKind::Nbt,
        "nbt_tag" => ArgKind::NbtTag,
        "nbt_path" => ArgKind::NbtPath,
        "item_predicate" => ArgKind::ItemPredicate,
        "slot" => ArgKind::Slot,
        "slots" => ArgKind::Slots,
        "particle" => ArgKind::Particle,
        "message" => ArgKind::Message,
        "score_holder" => ArgKind::ScoreHolder,
        "score_holders" => ArgKind::ScoreHolders,
        t if t.starts_with("resource(") => {
            ArgKind::Resource(registry(t, "resource(").ok_or("the registry is unknown")?)
        }
        t if t.starts_with("resource_or_tag(") => ArgKind::ResourceOrTag(
            registry(t, "resource_or_tag(").ok_or("the registry is unknown")?,
        ),
        "item" => ArgKind::Item,
        "world" => ArgKind::World,
        "offline_player" => ArgKind::OfflinePlayer,
        "int" => ArgKind::Int {
            min: i32::MIN,
            max: i32::MAX,
        },
        t if t.starts_with("int(") => range(t).ok_or("the range is `int(min..max)`")?,
        t if t.contains('|') && t.split('|').all(is_word) => {
            ArgKind::Choice(t.split('|').map(str::to_owned).collect())
        }
        _ => return Err("the kind is unknown"),
    })
}

fn registry(t: &str, kind: &str) -> Option<String> {
    let name = t.strip_prefix(kind)?.strip_suffix(')')?;
    super::REGISTRIES.contains(&name).then(|| name.to_owned())
}

fn range(t: &str) -> Option<ArgKind> {
    let (min, max) = t
        .strip_prefix("int(")?
        .strip_suffix(')')?
        .split_once("..")?;
    let (min, max) = (min.parse().ok()?, max.parse().ok()?);
    (min <= max).then_some(ArgKind::Int { min, max })
}

fn decimal_range(t: &str) -> Option<ArgKind> {
    let (min, max) = t
        .strip_prefix("decimal(")?
        .strip_suffix(')')?
        .split_once("..")?;
    let (min, max): (f64, f64) = (min.parse().ok()?, max.parse().ok()?);
    (min.is_finite() && max.is_finite() && min <= max).then_some(ArgKind::Decimal { min, max })
}

fn part(text: &str) -> Result<Part, &'static str> {
    if let Some(arg) = text.strip_prefix('<').and_then(|t| t.strip_suffix('>')) {
        let (name, k) = arg.split_once(':').ok_or("an argument has a kind")?;
        if !is_name(name) {
            return Err("the name is lower case letters, digits, `_` and `-`");
        }
        return Ok(Part::Arg {
            name: name.to_owned(),
            kind: kind(k)?,
            asks: false,
        });
    }
    // `*` alone is a word to type, as in vanilla's `random reset *`.
    if is_word(text) || text == "*" {
        return Ok(Part::Literal(text.to_owned()));
    }
    Err("a word is `*`, or letters, digits, `_` and `-`")
}

/// Reads one syntax, such as `join <team:red|blue>`. An empty string is the
/// command's name alone.
///
/// # Errors
///
/// The first part that is wrong, or an argument after a `text` argument.
pub fn parse_syntax(text: &str) -> Result<Syntax, SyntaxError> {
    let mut out = Syntax::new();
    for word in text.split_whitespace() {
        let fail = |reason| SyntaxError {
            part: word.to_owned(),
            reason,
        };
        if matches!(out.last(), Some(Part::Arg { kind, .. }) if kind.greedy()) {
            return Err(fail("nothing comes after a `text` or `message` argument"));
        }
        out.push(part(word).map_err(fail)?);
    }
    Ok(out)
}

/// Reads a syntax whose last arguments may be written `[name:kind]`, to say that a sender
/// may leave them out. Gives the whole syntax and how many of its parts must be typed.
///
/// # Errors
///
/// As [`parse_syntax`], or a part that must be typed after one that may be left out.
pub fn parse_optional(text: &str) -> Result<(Syntax, usize), SyntaxError> {
    let mut required = None;
    let mut plain = Vec::new();
    for (at, word) in text.split_whitespace().enumerate() {
        if let Some(arg) = word.strip_prefix('[').and_then(|w| w.strip_suffix(']')) {
            required.get_or_insert(at);
            plain.push(format!("<{arg}>"));
        } else if required.is_some() {
            return Err(SyntaxError {
                part: word.to_owned(),
                reason: "only optional arguments come after an optional one",
            });
        } else {
            plain.push(word.to_owned());
        }
    }
    let syntax = parse_syntax(&plain.join(" "))?;
    let required = required.unwrap_or(syntax.len());
    Ok((syntax, required))
}

/// A syntax as `help` shows it.
#[must_use]
pub fn usage(syntax: &[Part]) -> String {
    let part = |p: &Part| match p {
        Part::Literal(l) => l.clone(),
        Part::Arg {
            kind: ArgKind::Choice(c),
            ..
        } => format!("({})", c.join("|")),
        Part::Arg { name, .. } => format!("<{name}>"),
    };
    syntax.iter().map(part).collect::<Vec<_>>().join(" ")
}
