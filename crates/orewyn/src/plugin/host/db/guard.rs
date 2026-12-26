//! Keeps the `SQLite` text of a plugin inside its database
//! ([ADR-0524](../../../../docs/adr/ADR-0524-plugin-sql-names-no-file.md)).

use crate::plugin::host::db::error::Error;

/// The words that reach a file: they start the only statements of `SQLite` that
/// can name one, and `load_extension` loads one. `SQLite` takes the first four
/// as names too; a plugin quotes such a name.
const REFUSED: [&str; 5] = ["attach", "detach", "vacuum", "pragma", "load_extension"];

/// Refuses `sql` when one of [`REFUSED`] stands outside quotes and comments,
/// wherever it stands, so no rule about where a statement starts matters.
///
/// It reads the text as the tokenizer of `SQLite` does. What it cannot read
/// the same way, it refuses: a NUL, and the variables `$a(…)`, `@a`, `:a` and
/// `#a`, which can hold a quote.
pub(super) fn check(sql: &str) -> Result<(), Error> {
    // `sqlx` trims the text, by Unicode's idea of a space, before `SQLite`
    // reads it.
    let mut rest = sql.trim();
    while let Some(c) = rest.chars().next() {
        let used = match c {
            '\'' | '"' | '`' => past(rest, 1, c.encode_utf8(&mut [0; 4])),
            '[' => past(rest, 1, "]"),
            '-' if rest.starts_with("--") => past(rest, 2, "\n"),
            '/' if rest.starts_with("/*") => past(rest, 2, "*/"),
            '\0' | '$' | '@' | ':' | '#' => {
                return Err(Error::Refused(format!("`{}`", c.escape_default())));
            }
            c if part_of_word(c) => {
                let end = rest.find(|c| !part_of_word(c)).unwrap_or(rest.len());
                let word = rest.get(..end).unwrap_or(rest);
                if REFUSED.iter().any(|w| word.eq_ignore_ascii_case(w)) {
                    return Err(Error::Refused(format!("`{word}`")));
                }
                end
            }
            c => c.len_utf8(),
        };
        rest = rest.get(used..).unwrap_or_default();
    }
    Ok(())
}

/// The length of the quoted text or comment that starts `rest`: its opening of
/// `open` bytes, and all up to and with `close`.
fn past(rest: &str, open: usize, close: &str) -> usize {
    let body = rest.get(open..).unwrap_or_default();
    body.find(close)
        .map_or(rest.len(), |at| open + at + close.len())
}

/// Whether `c` belongs to a name or keyword. A byte order mark is a space to
/// `SQLite`.
fn part_of_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_' || c == '$' || (!c.is_ascii() && c != '\u{feff}')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_are_refused_outside_quotes_and_comments_only() {
        for sql in [
            "SELECT 'attach''', \"pragma\", `vacuum`, [detach] -- attach",
            "SELECT 1 /* pragma */ FROM pragma_table_info('t') WHERE a$b = ?1",
            "SELECT attached, é_vacuum, x'00' /* open",
        ] {
            assert!(check(sql).is_ok(), "{sql}");
        }
        for sql in [
            "Attach 'f' AS x",
            "SELECT '--'; VACUUM",
            "SELECT 1 --\n;PRAGMA a",
            "SELECT 1 - 1;detach x",
            "SELECT ?;\u{feff}vacuum",
            "\u{a0}ATTACH 'f' AS x",
            "SELECT $a('); ATTACH 'f' AS x",
            "SELECT :a, @b, #c",
            "SELECT 1\0",
        ] {
            assert!(check(sql).is_err(), "{sql}");
        }
    }
}
