//! The dates of vanilla's ban lists: `yyyy-MM-dd HH:mm:ss Z`.

use std::time::{SystemTime, UNIX_EPOCH};

fn seconds(at: SystemTime) -> i64 {
    at.duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}

/// Days since 1970-01-01 of a date (Howard Hinnant's `days_from_civil`).
const fn days(year: i64, month: i64, day: i64) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// The date of a day since 1970-01-01.
const fn date(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400;
    (if month <= 2 { year + 1 } else { year }, month, day)
}

fn format(at: i64) -> String {
    let (year, month, day) = date(at.div_euclid(86_400));
    let in_day = at.rem_euclid(86_400);
    let (hour, minute, second) = (in_day / 3600, in_day / 60 % 60, in_day % 60);
    format!("{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}:{second:02} +0000")
}

fn parse(text: &str) -> Option<i64> {
    let mut parts = text.split_whitespace();
    let [year, month, day] = three(parts.next()?, '-')?;
    let [hour, minute, second] = three(parts.next()?, ':')?;
    let zone = parts.next()?;
    let sign = if zone.starts_with('-') { -1 } else { 1 };
    let hhmm = i64::from(zone.get(1..)?.parse::<i32>().ok()?);
    let offset = sign * (hhmm / 100 * 3600 + hhmm % 100 * 60);
    Some(days(year, month, day) * 86_400 + hour * 3600 + minute * 60 + second - offset)
}

/// Three numbers of 32 bits, so that the sums over them cannot overflow.
fn three(text: &str, separator: char) -> Option<[i64; 3]> {
    let mut numbers = text
        .split(separator)
        .map(|n| n.parse::<i32>().map(i64::from));
    Some([
        numbers.next()?.ok()?,
        numbers.next()?.ok()?,
        numbers.next()?.ok()?,
    ])
}

/// An ISO 8601 instant as Java reads it: `2030-01-01T12:00:00Z`, with an
/// offset in place of `Z` and a fraction of a second, which is dropped.
#[must_use]
pub fn parse_iso_time(text: &str) -> Option<i64> {
    let (day, rest) = text.split_once('T')?;
    let at = rest.find(['Z', 'z', '+', '-'])?;
    let (clock, zone) = rest.split_at(at);
    let clock = clock.split('.').next()?;
    let zone = match zone {
        "Z" | "z" => "+0000".to_owned(),
        offset => offset.replace(':', ""),
    };
    (zone.len() == 5).then_some(())?;
    parse(&format!("{day} {clock} {zone}"))
}

/// `at` in seconds since 1970 as ISO 8601.
#[must_use]
pub fn iso_time(at: i64) -> String {
    format(at).replacen(' ', "T", 1).replace(" +0000", "Z")
}

/// An ISO 8601 instant in the format of the files.
pub(super) fn file_time(iso: &str) -> Option<String> {
    parse_iso_time(iso).map(format)
}

/// An `expires` of a file as ISO 8601; `None` for `forever`.
pub(super) fn iso_from_file(expires: &str) -> Option<String> {
    parse(expires).map(iso_time)
}

/// The wall time `now`, in the format of the files.
pub(super) fn stamp(now: SystemTime) -> String {
    format(seconds(now))
}

/// The time `seconds_from_now` after `now`, in the format of the files.
#[must_use]
pub fn file_time_in(now: SystemTime, seconds_from_now: i64) -> String {
    format(seconds(now).saturating_add(seconds_from_now))
}

/// Whether an `expires` value lies in the past. `forever` and a value that
/// is no date never pass.
#[must_use]
pub fn file_time_passed(now: SystemTime, expires: &str) -> bool {
    parse(expires).is_some_and(|at| at < seconds(now))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_are_vanillas_and_zones_count() {
        assert_eq!(format(1_735_689_600), "2025-01-01 00:00:00 +0000");
        assert_eq!(parse("2025-01-01 01:00:00 +0100"), Some(1_735_689_600));
        let now = UNIX_EPOCH + std::time::Duration::from_secs(1_735_689_600);
        assert!(file_time_passed(now, "2000-02-29 12:00:00 +0000"));
        assert!(!file_time_passed(now, "forever"));
    }

    #[test]
    fn a_number_that_would_overflow_is_no_date() {
        for text in [
            "9000000000000000000-01-01 00:00:00 +0000",
            "2025-01-01 9000000000000000000:00:00 +0000",
            "2025-01-01 00:00:00 +9000000000000000000",
        ] {
            assert!(!file_time_passed(UNIX_EPOCH, text), "{text}");
        }
        assert_eq!(parse_iso_time("9000000000000000000-01-01T00:00:00Z"), None);
    }

    #[test]
    fn iso_times_are_javas() {
        let at = Some(1_735_689_600);
        for text in [
            "2025-01-01T00:00:00Z",
            "2025-01-01T01:00:00+01:00",
            "2025-01-01T00:00:00.5Z",
        ] {
            assert_eq!(parse_iso_time(text), at, "{text}");
        }
        assert_eq!(iso_time(1_735_689_600), "2025-01-01T00:00:00Z");
        for text in ["2025-01-01", "2025-01-01T00:00:00", "soon"] {
            assert_eq!(parse_iso_time(text), None, "{text}");
        }
    }
}
