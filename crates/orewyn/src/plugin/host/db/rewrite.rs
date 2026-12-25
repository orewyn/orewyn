//! Turns the portable SQL of a plugin into the SQL of one database: `{{name}}`
//! becomes the real table name, and `?` becomes `$1`, `$2`, … for
//! `PostgreSQL`. Quoted text and comments stay as they are. `SQLite` text that
//! reaches a file is refused.

use crate::plugin::host::db::error::Error;
use crate::plugin::host::db::guard;
use crate::plugin::host::db::namespace::Namespace;
use crate::plugin::host::db::url::Kind;

/// The end of the quoted text or comment that starts `rest`, if one does.
fn skip(rest: &str) -> Option<&str> {
    let (open, close) = [
        ("'", "'"),
        ("\"", "\""),
        ("`", "`"),
        ("--", "\n"),
        ("/*", "*/"),
        ("$$", "$$"),
    ]
    .into_iter()
    .find(|(open, _)| rest.starts_with(open))?;
    let body = rest.get(open.len()..)?;
    let end = body.find(close).map_or(body.len(), |at| at + close.len());
    rest.get(..open.len() + end)
}

pub(crate) fn rewrite(sql: &str, ns: &Namespace, kind: Kind) -> Result<String, Error> {
    let mut out = String::with_capacity(sql.len());
    let mut params = 0_u32;
    let mut rest = sql;
    while let Some(c) = rest.chars().next() {
        let used = if let Some(quoted) = skip(rest) {
            out.push_str(quoted);
            quoted.len()
        } else if let Some(tail) = rest.strip_prefix("{{") {
            let (name, _) = tail
                .split_once("}}")
                .ok_or_else(|| Error::Name(format!("`{{{{` without `}}}}` in `{sql}`")))?;
            out.push_str(&ns.table(name)?);
            name.len() + 4
        } else if c == '?' && kind == Kind::Postgres {
            params += 1;
            out.push('$');
            out.push_str(&params.to_string());
            1
        } else {
            out.push(c);
            c.len_utf8()
        };
        rest = rest.get(used..).unwrap_or_default();
    }
    if kind == Kind::Sqlite {
        guard::check(&out)?;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_parameters_are_replaced_outside_quotes_only() {
        let ns = Namespace::new("a_", "_z", None).unwrap();
        let sql = "SELECT '?{{x}}' FROM {{t}} WHERE a = ? -- ?\n AND b = ? /* {{t}} */";
        assert_eq!(
            rewrite(sql, &ns, Kind::Postgres).unwrap(),
            "SELECT '?{{x}}' FROM a_t_z WHERE a = $1 -- ?\n AND b = $2 /* {{t}} */"
        );
        assert_eq!(rewrite("é ?", &ns, Kind::MySql).unwrap(), "é ?");
        assert!(rewrite("{{t", &ns, Kind::Sqlite).is_err());
        assert!(rewrite("{{t;drop}}", &ns, Kind::Sqlite).is_err());
    }
}
