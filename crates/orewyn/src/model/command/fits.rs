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
        | ArgKind::OfflinePlayer => true,
        ArgKind::BlockPos => block_coordinate(word),
        ArgKind::Int { min, max } => word.parse::<i32>().is_ok_and(|v| v >= *min && v <= *max),
        ArgKind::Bool => word == "true" || word == "false",
        ArgKind::Player | ArgKind::Players | ArgKind::Entity | ArgKind::Entities => selector(word),
        ArgKind::Position | ArgKind::Rotation => coordinate(word),
        ArgKind::Choice(c) => c.iter().any(|c| c == word),
        ArgKind::Decimal { .. } | ArgKind::Duration => why(kind, word).is_none(),
    }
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
            '{' | '[' => depth += 1,
            '}' | ']' => depth = depth.saturating_sub(1),
            '"' | '\'' if depth > 0 => quote = Some(c),
            ' ' if depth == 0 => return at,
            _ => {}
        }
    }
    rest.len()
}

/// Whether an argument may hold spaces inside brackets and quotes.
pub(super) fn spans(kind: &ArgKind, word: Option<&(usize, &str)>) -> bool {
    match kind {
        ArgKind::Block | ArgKind::BlockPredicate => true,
        ArgKind::Player | ArgKind::Players | ArgKind::Entity | ArgKind::Entities => {
            word.is_some_and(|(_, w)| w.starts_with('@'))
        }
        _ => false,
    }
}
