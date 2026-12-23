//! Legacy colour codes: `&a`, `&l`, `&#rrggbb` and the like, as config
//! files of other servers write them.

use alloc::string::String;

use super::color::{NAMED, Rgb};
use super::{Text, push_span, style};

/// Parses legacy codes into a [`Text`]. `prefix` is the code character,
/// usually `&` (configs) or `§` (the client's own).
///
/// A colour code (`0` to `9`, `a` to `f`, or `#` and six hex digits)
/// starts a new colour and clears the style, as the client does. `k`, `l`,
/// `m`, `n` and `o` add obfuscated, bold, strikethrough, underlined and
/// italic; `r` resets. Anything else after the prefix stays as it is.
///
/// ```
/// use orewyn::text::legacy;
///
/// let t = legacy("&6Gold &lbold&r plain", '&');
/// assert_eq!(t.plain_text(), "Gold bold plain");
/// assert_eq!(t.0[0].color.as_deref(), Some("gold"));
/// assert_eq!(t.0[1].style, orewyn::text::style::BOLD);
/// ```
#[must_use]
pub fn legacy(source: &str, prefix: char) -> Text {
    let mut out = Text::default();
    let mut color: Option<String> = None;
    let mut bits = 0u8;
    let mut run = String::new();
    let mut rest = source;
    while let Some(ch) = rest.chars().next() {
        rest = &rest[ch.len_utf8()..];
        let Some(code) = rest.chars().next().filter(|_| ch == prefix) else {
            run.push(ch);
            continue;
        };
        let lower = code.to_ascii_lowercase();
        let hex = rest
            .get(1..7)
            .filter(|_| code == '#')
            .and_then(|h| Rgb::parse(&alloc::format!("#{h}")));
        let named = NAMED.iter().find(|(_, c, _)| *c == lower);
        let flag = style_of(lower);
        if hex.is_none() && named.is_none() && flag.is_none() && lower != 'r' {
            run.push(ch);
            continue;
        }
        push_span(&mut out, core::mem::take(&mut run), color.clone(), bits);
        if let Some(c) = hex {
            (color, bits) = (Some(c.hex()), 0);
            rest = &rest[7..];
            continue;
        }
        rest = &rest[code.len_utf8()..];
        match (named, flag) {
            (Some((name, _, _)), _) => (color, bits) = (Some(String::from(*name)), 0),
            (None, Some(f)) => bits |= f,
            (None, None) => (color, bits) = (None, 0),
        }
    }
    push_span(&mut out, run, color, bits);
    out
}

const fn style_of(code: char) -> Option<u8> {
    match code {
        'k' => Some(style::OBFUSCATED),
        'l' => Some(style::BOLD),
        'm' => Some(style::STRIKETHROUGH),
        'n' => Some(style::UNDERLINED),
        'o' => Some(style::ITALIC),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_colours_and_resets() {
        let t = legacy("&#FF0000red&rnone", '&');
        assert_eq!(t.0[0].color.as_deref(), Some("#ff0000"));
        assert_eq!(t.0[1].color, None);
        assert_eq!(t.plain_text(), "rednone");
    }

    #[test]
    fn a_colour_clears_the_style() {
        let t = legacy("§l§cred", '§');
        assert_eq!(t.0.len(), 1);
        assert_eq!((t.0[0].color.as_deref(), t.0[0].style), (Some("red"), 0));
    }

    #[test]
    fn unknown_codes_and_a_trailing_prefix_stay() {
        assert_eq!(legacy("50&z off &", '&').plain_text(), "50&z off &");
        assert_eq!(legacy("&#12zz", '&').plain_text(), "&#12zz");
    }
}
