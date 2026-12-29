//! A TOML settings file as a tree with the line of each value.

use orewyn_shared::world::config::{ConfigNode, ConfigValue};
use toml::de::{DeTable, DeValue};

use crate::toml_error::told_de;

pub(super) fn tree(text: &str) -> Result<ConfigNode, String> {
    let table = DeTable::parse(text).map_err(|e| told_de(&e, text))?;
    let lines: Vec<usize> = text.match_indices('\n').map(|(at, _)| at).collect();
    Ok(ConfigNode {
        line: 1,
        value: table_of(table.into_inner(), &lines)?,
    })
}

fn line(lines: &[usize], at: usize) -> u32 {
    u32::try_from(lines.partition_point(|&end| end < at) + 1).unwrap_or(u32::MAX)
}

fn table_of(table: DeTable<'_>, lines: &[usize]) -> Result<ConfigValue, String> {
    let mut entries = table
        .into_iter()
        .map(|(key, value)| {
            let at = key.span().start;
            let node = ConfigNode {
                line: line(lines, at),
                value: {
                    let start = value.span().start;
                    value_of(value.into_inner(), start, lines)?
                },
            };
            Ok((at, key.into_inner().into_owned(), node))
        })
        .collect::<Result<Vec<_>, String>>()?;
    // As the admin wrote them, not by name.
    entries.sort_by_key(|(at, _, _)| *at);
    Ok(ConfigValue::Table(
        entries.into_iter().map(|(_, k, v)| (k, v)).collect(),
    ))
}

/// A number that does not fit, by its line: it can be a secret.
fn at_line(lines: &[usize], at: usize, why: &dyn std::fmt::Display) -> String {
    format!("line {}: {why}", line(lines, at))
}

fn value_of(value: DeValue<'_>, at: usize, lines: &[usize]) -> Result<ConfigValue, String> {
    Ok(match value {
        DeValue::String(s) => ConfigValue::Text(s.into_owned()),
        DeValue::Integer(n) => ConfigValue::Integer(
            i64::from_str_radix(n.as_str(), n.radix()).map_err(|e| at_line(lines, at, &e))?,
        ),
        DeValue::Float(f) => {
            ConfigValue::Float(f.as_str().parse().map_err(|e| at_line(lines, at, &e))?)
        }
        DeValue::Boolean(b) => ConfigValue::Bool(b),
        DeValue::Datetime(d) => ConfigValue::Text(d.to_string()),
        DeValue::Array(items) => ConfigValue::List(
            items
                .into_iter()
                .map(|item| {
                    let at = item.span().start;
                    Ok(ConfigNode {
                        line: line(lines, at),
                        value: value_of(item.into_inner(), at, lines)?,
                    })
                })
                .collect::<Result<_, String>>()?,
        ),
        DeValue::Table(table) => table_of(table, lines)?,
    })
}
