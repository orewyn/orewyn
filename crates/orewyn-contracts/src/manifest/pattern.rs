//! One entry of the `[named-permission-patterns]` table: a family of permissions, said by a
//! regular expression
//! ([ADR-3536](../../../../../docs/adr/ADR-3536-permissions-by-regular-expression.md)).

use std::collections::BTreeMap;

use super::commands::{NamedPermission, invalid, vendor};
use super::expression::Expression;
use crate::plugin::error::ManifestError;
use crate::plugin::id::PluginId;

/// The permissions that a regular expression matches, which is never expanded into names.
#[derive(Debug, Clone)]
pub struct PermissionPattern {
    /// The expression, as the manifest has it.
    pub expression: String,
    /// The text that every name of the family starts with, up to its last `:` or `.`.
    pub prefix: String,
    /// The level and the description of every name of the family.
    pub declared: NamedPermission,
    whole: Expression,
}

impl PartialEq for PermissionPattern {
    fn eq(&self, other: &Self) -> bool {
        (&self.expression, &self.declared) == (&other.expression, &other.declared)
    }
}

impl Eq for PermissionPattern {}

impl PermissionPattern {
    /// Whether `name` is a permission of the family: the expression matches all of it, in
    /// linear time.
    #[must_use]
    pub fn matches(&self, name: &str) -> bool {
        name.starts_with(&self.prefix) && !name.contains('*') && self.whole.matches(name)
    }

    /// Compiles the expression of a plugin of `vendor`, or says why it is refused.
    fn new(vendor: &str, expression: String, declared: NamedPermission) -> Result<Self, String> {
        let whole = Expression::new(&expression)?;
        let mut prefix = whole.fixed.clone();
        prefix.truncate(prefix.rfind([':', '.']).map_or(0, |at| at + 1));
        if !prefix.starts_with(&format!("{vendor}:")) {
            let shown = expression.escape_debug();
            return Err(format!(
                "the expression `{shown}` must start with the fixed text `{vendor}:`"
            ));
        }
        Ok(Self {
            expression,
            prefix,
            declared,
            whole,
        })
    }
}

/// Reads the `[named-permission-patterns]` table of one plugin.
pub(super) fn patterns(
    id: &PluginId,
    table: BTreeMap<String, NamedPermission>,
) -> Result<BTreeMap<String, PermissionPattern>, ManifestError> {
    let vendor = vendor(id);
    let mut out: BTreeMap<String, PermissionPattern> = BTreeMap::new();
    for (expression, declared) in table {
        let pattern = PermissionPattern::new(&vendor, expression.clone(), declared)
            .map_err(|reason| invalid(id, reason))?;
        let overlaps = |o: &&PermissionPattern| {
            o.prefix.starts_with(&pattern.prefix) || pattern.prefix.starts_with(&o.prefix)
        };
        if let Some(other) = out.values().find(overlaps) {
            return Err(invalid(
                id,
                format!(
                    "the expressions `{}` and `{}` start with the same fixed text; write them as one with `|`",
                    other.expression, pattern.expression
                ),
            ));
        }
        out.insert(expression, pattern);
    }
    Ok(out)
}
