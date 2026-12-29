//! What a JSON value may look like, and the check of a value against it. A form reads what the
//! client's codec of the same entry reads. An object with a key that its form does not name
//! is refused.

use std::collections::BTreeSet;

use serde_json::{Map, Value};

use crate::{ItemCheck, Known, full, valid_id};

/// One key of an object.
#[derive(Debug)]
pub(crate) struct Field {
    pub(crate) name: &'static str,
    pub(crate) form: &'static Form,
    pub(crate) required: bool,
}

pub(crate) const fn req(name: &'static str, form: &'static Form) -> Field {
    Field {
        name,
        form,
        required: true,
    }
}

pub(crate) const fn opt(name: &'static str, form: &'static Form) -> Field {
    Field {
        name,
        form,
        required: false,
    }
}

/// A variant of a dispatch: the name that selects it and the other keys.
pub(crate) type Variant = (&'static str, &'static [Field]);

#[derive(Debug)]
pub(crate) enum Form {
    /// A value that nobody reads.
    Anything,
    Bool,
    /// A whole number in an inclusive range.
    Int(i64, i64),
    /// A number in an inclusive range.
    Num(f64, f64),
    Str,
    /// Any well formed ID, which need not exist.
    Id,
    /// An entry of a registry.
    Entry(&'static str),
    /// An entry, a `#tag` or a list of entries of a registry.
    Entries(&'static str),
    /// A `#tag` of a registry.
    HashTag(&'static str),
    Word(&'static [&'static str]),
    List(&'static Form),
    /// An object of any keys.
    Map(&'static Form),
    Object(&'static [Field]),
    /// An object whose `key` names the variant.
    Dispatch(&'static str, &'static [Variant]),
    /// The first form that fits.
    Either(&'static [&'static Form]),
    Custom(fn(&Value, &mut Check<'_>) -> Result<(), String>),
}

/// The check of one entry.
pub(crate) struct Check<'a> {
    pub(crate) known: &'a dyn Known,
    /// What the conditions of the effect that is checked may look at.
    pub(crate) params: &'static [&'static str],
    /// Set while a dialog is checked: what checks the items that it shows.
    pub(crate) item: Option<ItemCheck<'a>>,
}

fn wrong(expected: &str, found: &Value) -> String {
    let found = found.to_string();
    let found: String = found.chars().take(60).collect();
    format!("expected {expected}, found `{found}`")
}

impl<'a> Check<'a> {
    pub(crate) fn new(known: &'a dyn Known) -> Self {
        Self {
            known,
            params: &[],
            item: None,
        }
    }

    pub(crate) fn value(&mut self, form: &Form, value: &Value) -> Result<(), String> {
        match form {
            Form::Anything => Ok(()),
            Form::Bool => value
                .is_boolean()
                .then_some(())
                .ok_or_else(|| wrong("a boolean", value)),
            Form::Int(min, max) => int(value, *min, *max),
            Form::Num(min, max) => num(value, *min, *max),
            Form::Str => value
                .is_string()
                .then_some(())
                .ok_or_else(|| wrong("a string", value)),
            Form::Id => id(value).map(drop),
            Form::Entry(registry) => self.entry(registry, value),
            Form::Entries(registry) => self.entries(registry, value),
            Form::HashTag(registry) => self.hash_tag(registry, value),
            Form::Word(words) => word(value, words),
            Form::List(of) => self.list(of, value),
            Form::Map(of) => self.map(of, value),
            Form::Object(fields) => self.object(fields, value, None),
            Form::Dispatch(key, variants) => self.dispatch(key, variants, value),
            Form::Either(forms) => self.either(forms, value),
            Form::Custom(check) => check(value, self),
        }
    }

    pub(crate) fn entry(&self, registry: &str, value: &Value) -> Result<(), String> {
        let id = id(value)?;
        let there = self.known.entry(registry, &id);
        there
            .then_some(())
            .ok_or_else(|| format!("there is no {registry} `{id}`"))
    }

    fn hash_tag(&self, registry: &str, value: &Value) -> Result<(), String> {
        let tag = value.as_str().and_then(|v| v.strip_prefix('#'));
        let tag = tag.ok_or_else(|| wrong("a `#tag`", value))?;
        let tag = full(tag);
        let there = valid_id(&tag) && self.known.tag(registry, &tag);
        there
            .then_some(())
            .ok_or_else(|| format!("there is no {registry} tag `#{tag}`"))
    }

    fn entries(&self, registry: &str, value: &Value) -> Result<(), String> {
        match value {
            Value::String(s) if s.starts_with('#') => self.hash_tag(registry, value),
            Value::Array(items) => items.iter().try_for_each(|v| self.entry(registry, v)),
            _ => self.entry(registry, value),
        }
    }

    fn list(&mut self, of: &Form, value: &Value) -> Result<(), String> {
        let items = value.as_array().ok_or_else(|| wrong("a list", value))?;
        items.iter().try_for_each(|v| self.value(of, v))
    }

    fn map(&mut self, of: &Form, value: &Value) -> Result<(), String> {
        let map = value.as_object().ok_or_else(|| wrong("an object", value))?;
        map.iter()
            .try_for_each(|(key, v)| self.value(of, v).map_err(|e| format!("{key}: {e}")))
    }

    pub(crate) fn object(
        &mut self,
        fields: &[Field],
        value: &Value,
        tag: Option<&str>,
    ) -> Result<(), String> {
        let map = value.as_object().ok_or_else(|| wrong("an object", value))?;
        let named = |key: &str| Some(key) == tag || fields.iter().any(|f| f.name == key);
        if let Some(key) = map.keys().find(|key| !named(key)) {
            let key: String = key.chars().take(60).collect();
            return Err(format!("`{key}` is a key that Orewyn does not check"));
        }
        fields.iter().try_for_each(|field| self.field(map, field))
    }

    fn field(&mut self, map: &Map<String, Value>, field: &Field) -> Result<(), String> {
        match map.get(field.name) {
            Some(v) => self
                .value(field.form, v)
                .map_err(|e| format!("{}: {e}", field.name)),
            None if field.required => Err(format!("`{}` is missing", field.name)),
            None => Ok(()),
        }
    }

    fn dispatch(&mut self, key: &str, variants: &[Variant], value: &Value) -> Result<(), String> {
        let name = value.get(key).and_then(Value::as_str);
        let name = name.ok_or_else(|| wrong(&format!("an object with `{key}`"), value))?;
        let name = full(name);
        let short = name.strip_prefix("minecraft:").unwrap_or(&name);
        let variant = variants.iter().find(|(v, _)| *v == short);
        let (_, fields) =
            variant.ok_or_else(|| format!("Orewyn does not check the {key} `{name}`"))?;
        self.object(fields, value, Some(key))
            .map_err(|e| format!("{short}: {e}"))
    }

    fn either(&mut self, forms: &[&Form], value: &Value) -> Result<(), String> {
        let mut last = String::new();
        for form in forms {
            match self.value(form, value) {
                Ok(()) => return Ok(()),
                Err(why) => last = why,
            }
        }
        Err(last)
    }
}

fn int(value: &Value, min: i64, max: i64) -> Result<(), String> {
    let number = value.as_i64().filter(|n| (min..=max).contains(n));
    number
        .map(drop)
        .ok_or_else(|| wrong(&format!("a whole number from {min} to {max}"), value))
}

/// The number as a `float` of the client, which is what most codecs read.
#[expect(
    clippy::cast_possible_truncation,
    reason = "the client narrows the number the same way"
)]
pub(crate) fn single(number: f64) -> f32 {
    number as f32
}

fn num(value: &Value, min: f64, max: f64) -> Result<(), String> {
    let number = value.as_f64().map(single).filter(|n| n.is_finite());
    let number = number.filter(|n| (single(min)..=single(max)).contains(n));
    number
        .map(drop)
        .ok_or_else(|| wrong(&format!("a number from {min} to {max}"), value))
}

/// Refuses two keys of an object that name the same thing, as `flags` and `minecraft:flags` do.
pub(crate) fn once(map: &Map<String, Value>) -> Result<(), String> {
    let mut seen = BTreeSet::new();
    match map.keys().find(|key| !seen.insert(full(key))) {
        Some(key) => Err(format!("`{}` is given twice", full(key))),
        None => Ok(()),
    }
}

/// The full ID that `value` is.
pub(crate) fn id(value: &Value) -> Result<String, String> {
    let text = value.as_str().filter(|s| valid_id(s));
    text.map(full).ok_or_else(|| wrong("an ID", value))
}

fn word(value: &Value, words: &[&str]) -> Result<(), String> {
    let found = value.as_str().is_some_and(|s| words.contains(&s));
    found
        .then_some(())
        .ok_or_else(|| wrong(&format!("one of {words:?}"), value))
}
