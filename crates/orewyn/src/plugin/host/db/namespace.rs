use crate::plugin::host::db::error::Error;

/// The longest identifier that all three databases keep in full.
const MAX_IDENTIFIER: usize = 63;

/// Where the tables of one plugin live: a prefix and a suffix on each table
/// name, a schema (a `MySQL` database, a `SQLite` file) of its own, or both.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct Namespace {
    prefix: String,
    suffix: String,
    schema: Option<String>,
}

impl Namespace {
    /// A checked namespace.
    ///
    /// # Errors
    ///
    /// A part with a character other than `a-z`, `0-9` and `_`, or one that is too long.
    pub fn new(prefix: &str, suffix: &str, schema: Option<&str>) -> Result<Self, Error> {
        check("prefix", prefix)?;
        check("suffix", suffix)?;
        if let Some(s) = schema {
            check("schema", s)?;
            if s.is_empty() {
                return Err(Error::Name("a schema name cannot be empty".to_owned()));
            }
        }
        Ok(Self {
            prefix: prefix.to_owned(),
            suffix: suffix.to_owned(),
            schema: schema.map(str::to_owned),
        })
    }

    /// The schema, when the plugin has one of its own.
    #[must_use]
    pub fn schema(&self) -> Option<&str> {
        self.schema.as_deref()
    }

    /// The real name of the plugin's table `name`.
    ///
    /// # Errors
    ///
    /// A name with other characters, or a result that is too long.
    pub fn table(&self, name: &str) -> Result<String, Error> {
        check("table", name)?;
        let full = format!("{}{name}{}", self.prefix, self.suffix);
        if name.is_empty() || full.len() > MAX_IDENTIFIER {
            return Err(Error::Name(format!(
                "the table name `{full}` must have 1 to {MAX_IDENTIFIER} characters"
            )));
        }
        Ok(full)
    }
}

fn check(what: &str, text: &str) -> Result<(), Error> {
    let allowed = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_';
    if text.len() <= MAX_IDENTIFIER && text.chars().all(allowed) {
        return Ok(());
    }
    Err(Error::Name(format!(
        "the {what} `{text}` may hold only a-z, 0-9 and _, at most {MAX_IDENTIFIER}"
    )))
}
