//! Which words fit which kind of argument.

use super::ArgKind;

fn coordinate(word: &str) -> bool {
    let rest = word.strip_prefix('~').unwrap_or(word);
    (word.starts_with('~') && rest.is_empty()) || rest.parse::<f64>().is_ok_and(f64::is_finite)
}

/// A coordinate of a block: a whole number, or `~` with any offset.
fn block_coordinate(word: &str) -> bool {
    if word.starts_with('~') {
        coordinate(word)
    } else {
        word.parse::<i32>().is_ok()
    }
}

/// A selector or a name. Which selectors an argument takes is checked when the command runs,
/// so that the sender is told why.
fn selector(word: &str) -> bool {
    match word.strip_prefix('@') {
        Some(rest) => {
            let (letter, options) = rest.split_at_checked(1).unwrap_or((rest, ""));
            "pnraes".contains(letter)
                && !letter.is_empty()
                && (options.is_empty() || (options.starts_with('[') && options.ends_with(']')))
        }
        // A name, or the UUID of an entity.
        None => word.len() <= 36,
    }
}

/// The bytes of the selector that starts `text`, if one does.
#[must_use]
pub fn selector_at(text: &str) -> Option<usize> {
    let letter = text.strip_prefix('@')?.chars().next()?;
    if !"pnraes".contains(letter) {
        return None;
    }
    let tail = text.get(2..).unwrap_or_default();
    if !tail.starts_with('[') {
        return Some(2);
    }
    Some(2 + block_end(tail))
}

/// A coordinate of local space, `^` with an offset.
fn local(word: &str) -> bool {
    word.strip_prefix('^')
        .is_some_and(|r| r.is_empty() || r.parse::<f64>().is_ok_and(f64::is_finite))
}

/// Whether every word is a coordinate, and local ones are not mixed with the others.
pub(super) fn vector(kind: &ArgKind, words: &[(usize, &str)]) -> Option<usize> {
    if words.iter().all(|(_, w)| local(w)) {
        return None;
    }
    words.iter().position(|(_, w)| !fits(kind, w))
}

/// Whether a word fits a one-word argument.
pub(super) fn fits(kind: &ArgKind, word: &str) -> bool {
    match kind {
        ArgKind::Word
        | ArgKind::Text
        | ArgKind::Block
        | ArgKind::BlockPredicate
        | ArgKind::Structure
        | ArgKind::Biome
        | ArgKind::Poi
        | ArgKind::Item
        | ArgKind::World
        | ArgKind::OfflinePlayer
        | ArgKind::Swizzle
        | ArgKind::Id
        | ArgKind::Resource(_)
        | ArgKind::ResourceOrTag(_)
        | ArgKind::Quoted
        | ArgKind::Component
        | ArgKind::NbtTag
        | ArgKind::NbtPath
        | ArgKind::ItemPredicate
        | ArgKind::Slot
        | ArgKind::Slots
        | ArgKind::Particle
        | ArgKind::Message => true,
        ArgKind::IntRange => bounds_of::<i32>(word).is_some(),
        ArgKind::FloatRange => bounds_of::<f64>(word).is_some(),
        ArgKind::Uuid => uuid::Uuid::try_parse(word).is_ok(),
        ArgKind::Nbt => word.starts_with('{'),
        ArgKind::BlockPos | ArgKind::ColumnPos => block_coordinate(word),
        ArgKind::Int { min, max } => word.parse::<i32>().is_ok_and(|v| v >= *min && v <= *max),
        ArgKind::Bool => word == "true" || word == "false",
        ArgKind::Player | ArgKind::Players | ArgKind::Entity | ArgKind::Entities => selector(word),
        ArgKind::ScoreHolder | ArgKind::ScoreHolders => !word.starts_with('@') || selector(word),
        ArgKind::Position | ArgKind::Rotation | ArgKind::Angle | ArgKind::Vec2 => coordinate(word),
        ArgKind::Choice(c) => c.iter().any(|c| c == word),
        ArgKind::Decimal { .. } | ArgKind::Duration => why(kind, word).is_none(),
    }
}

/// The network NBT of `{v:<text>}`, when `text` is one SNBT value.
#[cfg(feature = "instance")]
#[must_use]
pub fn snbt_value(text: &str) -> Option<Vec<u8>> {
    held(text).map(|c| crate::wire::encode_to_vec(&c))
}

/// The SNBT value that `text` is.
#[cfg(feature = "instance")]
#[must_use]
pub fn snbt_tag(text: &str) -> Option<crate::wire::Nbt> {
    held(text)?.get("v").cloned()
}

/// `{v:<text>}`: the reader takes a compound, so the value goes in as its only one.
#[cfg(feature = "instance")]
fn held(text: &str) -> Option<crate::wire::NbtCompound> {
    let held = crate::wire::nbt::snbt::parse(&format!("{{v:{text}}}")).ok();
    held.filter(|c| c.len() == 1)
}

/// The two ends of a range: `a`, `a..b`, `..b` or `a..`.
#[must_use]
pub fn bounds_of<T: std::str::FromStr + Copy + PartialOrd>(
    word: &str,
) -> Option<(Option<T>, Option<T>)> {
    let (min, max) = word.split_once("..").unwrap_or((word, word));
    let end = |t: &str| {
        (!t.is_empty())
            .then(|| t.parse().ok())
            .map_or(Ok(None), |v| v.map(Some).ok_or(()))
    };
    let (min, max): (Option<T>, Option<T>) = (end(min).ok()?, end(max).ok()?);
    let ordered = min.zip(max).is_none_or(|(a, b)| a <= b);
    ((min.is_some() || max.is_some()) && ordered).then_some((min, max))
}

/// The ticks that a time means: a number with `d`, `s`, `t` or no unit, as in vanilla.
///
/// # Errors
///
/// What vanilla says of a time that is not one.
pub fn ticks(word: &str) -> Result<u32, String> {
    let digits = word.trim_end_matches(|c: char| !c.is_ascii_digit() && c != '.');
    let unit = match word.get(digits.len()..) {
        Some("d") => 24_000.0,
        Some("s") => 20.0,
        Some("t" | "") => 1.0,
        _ => return Err("Invalid unit".to_owned()),
    };
    let number: f32 = digits.parse().map_err(|_| "Expected float".to_owned())?;
    let ticks = (number * unit).round();
    if ticks < 0.0 {
        return Err(format!(
            "The tick count must not be less than 0, found {ticks}"
        ));
    }
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "not negative, and a float cast saturates"
    )]
    Ok(ticks as u32)
}

fn bounds<T: Copy + PartialOrd + std::fmt::Display>(
    what: &str,
    v: T,
    min: T,
    max: T,
) -> Option<String> {
    if v < min {
        return Some(format!("{what} must not be less than {min}, found {v}"));
    }
    (v > max).then(|| format!("{what} must not be more than {max}, found {v}"))
}

/// What vanilla says of a word that does not fit a number or a time; `None` when it fits or
/// vanilla has no words of its own for the kind.
pub(super) fn why(kind: &ArgKind, word: &str) -> Option<String> {
    match kind {
        ArgKind::Int { min, max } => match word.parse::<i32>() {
            Ok(v) => bounds("Integer", v, *min, *max),
            Err(_) => Some("Expected integer".to_owned()),
        },
        ArgKind::Decimal { min, max } => match word.parse::<f64>() {
            Ok(v) if v.is_finite() => bounds("Double", v, *min, *max),
            _ => Some("Expected double".to_owned()),
        },
        ArgKind::Duration => ticks(word).err(),
        _ => None,
    }
}

/// Where the block argument that starts `rest` ends: at the first space outside its
/// brackets and quotes. So `chest{CustomName:"My chest"}` is one argument.
pub(super) fn block_end(rest: &str) -> usize {
    end_at(rest, |c| c == ' ')
}

/// Where the part of `rest` ends that the first `stop` outside its brackets and quotes ends.
#[must_use]
pub fn end_at(rest: &str, stop: impl Fn(char) -> bool) -> usize {
    let (mut depth, mut quote, mut escaped) = (0usize, None, false);
    for (at, c) in rest.char_indices() {
        if let Some(open) = quote {
            if !escaped && c == open {
                quote = None;
            }
            escaped = !escaped && c == '\\';
            continue;
        }
        match c {
            _ if depth == 0 && stop(c) => return at,
            '{' | '[' => depth += 1,
            '}' | ']' => depth = depth.saturating_sub(1),
            '"' | '\'' if depth > 0 || at == 0 => quote = Some(c),
            _ => {}
        }
    }
    rest.len()
}

/// Whether an argument may hold spaces inside brackets and quotes.
pub(super) fn spans(kind: &ArgKind, word: Option<&(usize, &str)>) -> bool {
    match kind {
        ArgKind::Block
        | ArgKind::BlockPredicate
        | ArgKind::Quoted
        | ArgKind::Component
        | ArgKind::Nbt
        | ArgKind::NbtTag
        | ArgKind::NbtPath
        | ArgKind::ItemPredicate
        | ArgKind::Particle => true,
        ArgKind::Item => word.is_some_and(|(_, w)| w.contains('[')),
        ArgKind::Player
        | ArgKind::Players
        | ArgKind::Entity
        | ArgKind::Entities
        | ArgKind::ScoreHolder
        | ArgKind::ScoreHolders
        | ArgKind::OfflinePlayer => word.is_some_and(|(_, w)| w.starts_with('@')),
        _ => false,
    }
}
