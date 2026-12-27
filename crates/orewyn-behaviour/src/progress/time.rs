use std::fmt;

use crate::vanilla::progress::Error;

/// An instant as vanilla writes it: `2026-12-22 10:11:12 +0100`.
///
/// The caller supplies the time; this crate never reads a clock.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Timestamp {
    /// Seconds since the Unix epoch, UTC.
    pub epoch_seconds: i64,
    /// The offset to write the time in, in minutes east of UTC.
    pub offset_minutes: i16,
}

impl Timestamp {
    /// A time written in UTC.
    #[must_use]
    pub fn utc(epoch_seconds: i64) -> Self {
        Self {
            epoch_seconds,
            offset_minutes: 0,
        }
    }

    /// Parses `yyyy-MM-dd HH:mm:ss Z`.
    ///
    /// # Errors
    ///
    /// Fails when the text does not have that form.
    pub fn parse(text: &str) -> Result<Self, Error> {
        parse(text).ok_or_else(|| Error::invalid(text, "not a `yyyy-MM-dd HH:mm:ss Z` time"))
    }
}

fn parse(text: &str) -> Option<Timestamp> {
    let (date, rest) = text.split_once(' ')?;
    let (time, zone) = rest.split_once(' ')?;
    let num = |s: &str| {
        s.bytes()
            .all(|b| b.is_ascii_digit())
            .then(|| s.parse::<i64>().ok())?
    };
    let mut date = date.splitn(3, '-');
    let (year, month, day) = (num(date.next()?)?, num(date.next()?)?, num(date.next()?)?);
    let mut time = time.splitn(3, ':');
    let (hour, min, sec) = (num(time.next()?)?, num(time.next()?)?, num(time.next()?)?);
    let sign: i64 = match zone.get(..1)? {
        "+" => 1,
        "-" => -1,
        _ => return None,
    };
    let zone = num(zone.get(1..).filter(|z| z.len() == 4)?)?;
    let offset = sign * (zone / 100 * 60 + zone % 100);
    let valid = (1..=12).contains(&month) && (1..=31).contains(&day) && year <= 999_999;
    if !valid || hour > 23 || min > 59 || sec > 60 {
        return None;
    }
    let local = days_from_civil(year, month, day) * 86_400 + hour * 3600 + min * 60 + sec;
    Some(Timestamp {
        epoch_seconds: local - offset * 60,
        offset_minutes: i16::try_from(offset).ok()?,
    })
}

/// Days since 1970-01-01 (Howard Hinnant's `days_from_civil`).
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let doy = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// The inverse of [`days_from_civil`].
fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

impl fmt::Display for Timestamp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let offset = i64::from(self.offset_minutes);
        let local = self.epoch_seconds.saturating_add(offset * 60);
        let (year, month, day) = civil_from_days(local.div_euclid(86_400));
        let secs = local.rem_euclid(86_400);
        let (hour, min, sec) = (secs / 3600, secs / 60 % 60, secs % 60);
        let sign = if offset < 0 { '-' } else { '+' };
        let zone = offset.abs() / 60 * 100 + offset.abs() % 60;
        write!(
            f,
            "{year:04}-{month:02}-{day:02} {hour:02}:{min:02}:{sec:02} {sign}{zone:04}"
        )
    }
}

#[cfg(test)]
mod tests {
    use super::Timestamp;

    #[test]
    fn round_trips_with_offsets() {
        for text in [
            "1970-01-01 00:00:00 +0000",
            "2026-02-28 23:59:59 -0530",
            "2024-02-29 12:00:01 +1345",
        ] {
            assert_eq!(
                Timestamp::parse(text)
                    .map(|t| t.to_string())
                    .ok()
                    .as_deref(),
                Some(text)
            );
        }
        let epoch = Timestamp::parse("1970-01-02 01:00:00 +0100").map(|t| t.epoch_seconds);
        assert_eq!(epoch.ok(), Some(86_400));
        assert!(Timestamp::parse("2026-13-01 00:00:00 +0000").is_err());
        assert!(Timestamp::parse("yesterday").is_err());
    }
}
