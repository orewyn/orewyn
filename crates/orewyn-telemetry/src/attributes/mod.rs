//! The attributes of log lines, spans and metrics.

mod list;

pub use list::ALL;

/// What a value is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Text.
    Text,
    /// A whole number.
    Int,
    /// A number, in the unit that the description names.
    Double,
    /// Yes or no.
    Bool,
}

impl Kind {
    /// The name of the type in the OpenTelemetry conventions.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Text => "string",
            Self::Int => "int",
            Self::Double => "double",
            Self::Bool => "boolean",
        }
    }
}

/// The namespaces that extend the semantic conventions. `orewyn` is not among them: a name
/// says what a thing is, not whose code it is.
pub const OUR_NAMESPACES: &[&str] = &["cluster", "minecraft", "player", "plugin"];

/// One attribute.
#[derive(Debug, Clone, Copy)]
pub struct Attribute {
    /// The full name.
    pub name: &'static str,
    /// What its value is.
    pub kind: Kind,
    /// What it says.
    pub about: &'static str,
    /// Whether it may be on a metric: its values are few, and neither players
    /// nor time add to them.
    pub few_values: bool,
}

impl Attribute {
    const fn few(self) -> Self {
        Self {
            few_values: true,
            ..self
        }
    }

    /// Whether the name is an extension of ours, and not one of the
    /// OpenTelemetry semantic conventions.
    #[must_use]
    pub fn is_extension(&self) -> bool {
        OUR_NAMESPACES
            .iter()
            .any(|ours| self.name.split('.').next() == Some(ours))
    }
}

const fn text(name: &'static str, about: &'static str) -> Attribute {
    Attribute {
        name,
        kind: Kind::Text,
        about,
        few_values: false,
    }
}

const fn int(name: &'static str, about: &'static str) -> Attribute {
    Attribute {
        name,
        kind: Kind::Int,
        about,
        few_values: false,
    }
}

const fn double(name: &'static str, about: &'static str) -> Attribute {
    Attribute {
        name,
        kind: Kind::Double,
        about,
        few_values: false,
    }
}

const fn boolean(name: &'static str, about: &'static str) -> Attribute {
    Attribute {
        name,
        kind: Kind::Bool,
        about,
        few_values: false,
    }
}

/// The attribute with this name.
#[must_use]
pub fn find(name: &str) -> Option<&'static Attribute> {
    ALL.iter().find(|a| a.name == name)
}

#[cfg(test)]
mod tests;
