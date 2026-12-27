//! Reads a selector, with vanilla's rules about which option may stand where.

use super::{Base, Check, Filter, Range, Selector, Sort};

fn base(letter: &str) -> Option<Selector> {
    let (base, limit, sort) = match letter {
        "p" => (Base::Nearest, Some(1), Sort::Nearest),
        "n" => (Base::NearestEntity, Some(1), Sort::Nearest),
        "r" => (Base::Random, Some(1), Sort::Random),
        "a" => (Base::Players, None, Sort::Arbitrary),
        "e" => (Base::Entities, None, Sort::Arbitrary),
        "s" => (Base::Executor, None, Sort::Arbitrary),
        _ => return None,
    };
    Some(Selector {
        base,
        limit,
        sort,
        origin: [None; 3],
        delta: [None; 3],
        distance: None,
        checks: Vec::new(),
    })
}

/// The options between the brackets, split at the commas outside quotes and brackets.
fn options(inside: &str) -> Vec<&str> {
    let (mut out, mut start, mut depth) = (Vec::new(), 0, 0_usize);
    let (mut quote, mut escaped) = (None, false);
    for (at, c) in inside.char_indices() {
        if let Some(open) = quote {
            if !escaped && c == open {
                quote = None;
            }
            escaped = !escaped && c == '\\';
            continue;
        }
        match c {
            '"' | '\'' => quote = Some(c),
            '{' | '[' => depth += 1,
            '}' | ']' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                out.push(inside.get(start..at).unwrap_or_default());
                start = at + 1;
            }
            _ => {}
        }
    }
    out.push(inside.get(start..).unwrap_or_default());
    out.retain(|o| !o.trim().is_empty());
    out
}

fn unquoted(text: &str) -> String {
    let inner = ['"', '\'']
        .iter()
        .find_map(|q| text.strip_prefix(*q).and_then(|t| t.strip_suffix(*q)));
    match inner {
        Some(t) => t
            .replace("\\\"", "\"")
            .replace("\\'", "'")
            .replace("\\\\", "\\"),
        None => text.to_owned(),
    }
}

fn full_type(value: &str) -> String {
    match value.strip_prefix('#') {
        Some(tag) => format!("#{}", full_type(tag)),
        None if value.contains(':') => value.to_owned(),
        None => format!("minecraft:{value}"),
    }
}

/// The condition that `key=value` writes.
fn filter(key: &str, value: &str) -> Result<Filter, String> {
    let range = || Range::parse(value).ok_or_else(|| format!("Invalid range '{value}'"));
    Ok(match key {
        "name" => Filter::Name(unquoted(value)),
        "type" => Filter::Type(full_type(value)),
        "gamemode" => match value {
            "survival" | "creative" | "adventure" | "spectator" => {
                Filter::GameMode(value.to_owned())
            }
            _ => return Err(format!("Invalid or unknown game mode '{value}'")),
        },
        "level" => Filter::Level(range()?),
        "x_rotation" => Filter::Pitch(range()?),
        "y_rotation" => Filter::Yaw(range()?),
        "tag" => Filter::Tag(value.to_owned()),
        "team" => Filter::Untagged(value.to_owned()),
        "scores" => Filter::Scores(scores(value)?),
        "advancements" | "nbt" | "predicate" => {
            return Err(format!("orewyn does not support the option '{key}' yet"));
        }
        _ => return Err(format!("Unknown option '{key}'")),
    })
}

/// The ranges of `{kills=1..,deaths=0}`, which are whole numbers.
fn scores(value: &str) -> Result<Vec<(String, Range)>, String> {
    let inside = value.strip_prefix('{').and_then(|v| v.strip_suffix('}'));
    let inside = inside.ok_or_else(|| format!("Expected scores in braces, not '{value}'"))?;
    let entry = |entry: &str| {
        let (name, range) = entry.split_once('=')?;
        let whole = |v: Option<f64>| v.is_none_or(|v| v.fract() == 0.0);
        let range = Range::parse(range.trim()).filter(|r| whole(r.min) && whole(r.max))?;
        Some((name.trim().to_owned(), range))
    };
    let read = |e| entry(e).ok_or_else(|| format!("Invalid score '{}'", e.trim()));
    options(inside).into_iter().map(read).collect()
}

fn inapplicable(key: &str) -> String {
    format!("Option '{key}' isn't applicable here")
}

/// Whether an option that may stand once is there already. `name`, `type` and `gamemode`
/// may stand again with `!`, and `tag` always.
fn written(s: &Selector, key: &str, not: bool) -> bool {
    let has = |wanted: fn(&Filter) -> bool| s.checks.iter().any(|c| !c.not && wanted(&c.filter));
    match key {
        "x" => s.origin[0].is_some(),
        "y" => s.origin[1].is_some(),
        "z" => s.origin[2].is_some(),
        "dx" => s.delta[0].is_some(),
        "dy" => s.delta[1].is_some(),
        "dz" => s.delta[2].is_some(),
        "distance" => s.distance.is_some(),
        "name" => has(|f| matches!(f, Filter::Name(_))),
        "gamemode" => has(|f| matches!(f, Filter::GameMode(_))),
        "type" => !not && has(|f| matches!(f, Filter::Type(_))),
        "level" => has(|f| matches!(f, Filter::Level(_))),
        "x_rotation" => has(|f| matches!(f, Filter::Pitch(_))),
        "y_rotation" => has(|f| matches!(f, Filter::Yaw(_))),
        "scores" => has(|f| matches!(f, Filter::Scores(_))),
        _ => false,
    }
}

/// Sets the option `key` of the selector.
fn set(s: &mut Selector, key: &str, value: &str) -> Result<(), String> {
    let number = || {
        let n = value.parse::<f64>().ok().filter(|v| v.is_finite());
        n.ok_or_else(|| format!("Invalid number '{value}'"))
    };
    let (not, plain) = match value.strip_prefix('!') {
        Some(rest) => (true, rest.trim_start()),
        None => (false, value),
    };
    let axis = |key: &str| ["x", "y", "z"].iter().position(|a| *a == key);
    if written(s, key, not) || (not && key == "scores") {
        return Err(inapplicable(key));
    }
    match key {
        "x" | "y" | "z" => {
            if let Some(o) = axis(key).and_then(|i| s.origin.get_mut(i)) {
                *o = Some(number()?);
            }
        }
        "dx" | "dy" | "dz" => {
            let i = axis(key.trim_start_matches('d'));
            if let Some(d) = i.and_then(|i| s.delta.get_mut(i)) {
                *d = Some(number()?);
            }
        }
        "distance" => {
            let range = Range::parse(value).ok_or_else(|| format!("Invalid range '{value}'"))?;
            if range.min.is_some_and(|v| v < 0.0) || range.max.is_some_and(|v| v < 0.0) {
                return Err("Distance cannot be negative".to_owned());
            }
            s.distance = Some(range);
        }
        "limit" | "sort" if s.base == Base::Executor => return Err(inapplicable(key)),
        "limit" => {
            let n = value.parse::<usize>().ok().filter(|n| *n > 0);
            s.limit = Some(n.ok_or("Limit must be at least 1")?);
        }
        "sort" => {
            s.sort = match value {
                "arbitrary" => Sort::Arbitrary,
                "nearest" => Sort::Nearest,
                "furthest" => Sort::Furthest,
                "random" => Sort::Random,
                _ => return Err(format!("Invalid or unknown sort type '{value}'")),
            };
        }
        "type" if matches!(s.base, Base::Players | Base::Nearest | Base::Random) => {
            return Err(inapplicable(key));
        }
        _ => s.checks.push(Check {
            not,
            filter: filter(key, plain)?,
        }),
    }
    Ok(())
}

/// Reads a word that starts with `@`.
///
/// # Errors
///
/// What the sender is told.
pub fn parse(word: &str) -> Result<Selector, String> {
    let rest = word.strip_prefix('@').ok_or("Expected a selector")?;
    let (letter, inside) = match rest.split_once('[') {
        Some((letter, inside)) => (
            letter,
            inside.strip_suffix(']').ok_or("Expected end of options")?,
        ),
        None => (rest, ""),
    };
    let mut selector = base(letter).ok_or_else(|| format!("Unknown selector type '@{letter}'"))?;
    for option in options(inside) {
        let (key, value) = option
            .split_once('=')
            .ok_or_else(|| format!("Expected value for option '{}'", option.trim()))?;
        set(&mut selector, key.trim(), value.trim())?;
    }
    Ok(selector)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn options_are_read_and_refused_where_vanilla_refuses_them() {
        let read = parse("@e[type=item, distance=..5,limit=2,name=\"a, b\"]").map(|s| {
            let what = (s.in_one_world(), s.many(), s.includes_entities());
            (s.limit, s.checks.len(), what)
        });
        assert_eq!(read, Ok((Some(2), 2, (true, true, true))));
        for bad in [
            "@q",
            "@a[type=item]",
            "@s[limit=1]",
            "@a[distance=-1]",
            "@a[nbt={}]",
            "@a[x=1",
            "@e[distance=..1,distance=..9]",
            "@a[name=a,name=b]",
        ] {
            assert!(parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn scores_are_whole_ranges_in_braces() {
        let read = parse("@a[scores={kills=1..,deaths=0},limit=1]");
        let checks = read.map(|s| s.checks);
        let ranges = vec![
            ("kills".to_owned(), Range { min: Some(1.0), max: None }),
            ("deaths".to_owned(), Range { min: Some(0.0), max: Some(0.0) }),
        ];
        let wanted = Check {
            not: false,
            filter: Filter::Scores(ranges),
        };
        assert_eq!(checks, Ok(vec![wanted]));
        for bad in ["@a[scores=1]", "@a[scores={a=1.5}]", "@a[scores=!{a=1}]", "@a[scores={a}]"] {
            assert!(parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_range_of_angles_goes_over_the_back() {
        let back = Range::parse("170..-170");
        assert!(back.is_some_and(|r| r.holds_angle(180.0) && !r.holds_angle(0.0)));
    }
}
