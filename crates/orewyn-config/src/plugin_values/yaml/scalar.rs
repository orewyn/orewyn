//! What a YAML value without quotes is, by the core schema of YAML 1.2. What
//! YAML 1.1, which Bukkit reads, takes for something else is refused.

use orewyn_shared::world::config::ConfigValue;

const NOT_A_BOOLEAN: &str = "write true or false, or put quotes around it for text";
const LEADING_ZERO: &str = "a number starts with a zero; remove it, or put quotes around it";
const TOO_LARGE: &str = "a number does not fit";

/// `None` for `null`.
///
/// # Errors
///
/// Gives the reason, which holds no text of the file.
pub(super) fn plain(text: &str) -> Result<Option<ConfigValue>, &'static str> {
    let value = match text {
        "" | "~" | "null" | "Null" | "NULL" => return Ok(None),
        "true" | "True" | "TRUE" => ConfigValue::Bool(true),
        "false" | "False" | "FALSE" => ConfigValue::Bool(false),
        _ if ["yes", "no", "on", "off"]
            .iter()
            .any(|word| text.eq_ignore_ascii_case(word)) =>
        {
            return Err(NOT_A_BOOLEAN);
        }
        _ => match number(text)? {
            Some(number) => number,
            None => ConfigValue::Text(text.to_owned()),
        },
    };
    Ok(Some(value))
}

fn digits(text: &str, radix: u32) -> bool {
    !text.is_empty() && text.chars().all(|c| c.is_digit(radix))
}

/// The number that `text` is, or `None` when it is text.
fn number(text: &str) -> Result<Option<ConfigValue>, &'static str> {
    for (prefix, radix) in [("0x", 16), ("0o", 8)] {
        if let Some(rest) = text.strip_prefix(prefix).filter(|r| digits(r, radix)) {
            let n = i64::from_str_radix(rest, radix).map_err(|_| TOO_LARGE)?;
            return Ok(Some(ConfigValue::Integer(n)));
        }
    }
    let unsigned = text.strip_prefix(['+', '-']).unwrap_or(text);
    if digits(unsigned, 10) {
        if unsigned.len() > 1 && unsigned.starts_with('0') {
            return Err(LEADING_ZERO);
        }
        let n = text.parse().map_err(|_| TOO_LARGE)?;
        return Ok(Some(ConfigValue::Integer(n)));
    }
    let special = match unsigned {
        ".inf" | ".Inf" | ".INF" if text.starts_with('-') => Some(f64::NEG_INFINITY),
        ".inf" | ".Inf" | ".INF" => Some(f64::INFINITY),
        _ if matches!(text, ".nan" | ".NaN" | ".NAN") => Some(f64::NAN),
        _ => None,
    };
    if special.is_some() || !is_float(unsigned) {
        return Ok(special.map(ConfigValue::Float));
    }
    match text.parse::<f64>() {
        Ok(f) if f.is_finite() => Ok(Some(ConfigValue::Float(f))),
        _ => Err(TOO_LARGE),
    }
}

/// `.5`, `5.`, `5.5` and each with an exponent, or digits with an exponent.
fn is_float(unsigned: &str) -> bool {
    let (mantissa, exponent) = match unsigned.split_once(['e', 'E']) {
        Some((m, e)) => (m, Some(e.strip_prefix(['+', '-']).unwrap_or(e))),
        None => (unsigned, None),
    };
    let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let part = |p: &str| p.is_empty() || digits(p, 10);
    part(whole)
        && part(fraction)
        && !(whole.is_empty() && fraction.is_empty())
        && exponent.is_none_or(|e| digits(e, 10))
}
