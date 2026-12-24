//! Reads the typed JSON of [`Tag`]: an object with one key, the type name.

use serde_json::Value;

use super::{Compound, Tag};
use crate::world::prelude::{ToOwned, Vec};

impl Tag {
    /// The value of typed JSON, or `None` when it is malformed or a number does not fit its
    /// type.
    #[must_use]
    pub fn from_json(json: &Value) -> Option<Self> {
        let object = json.as_object().filter(|o| o.len() == 1)?;
        let (kind, value) = object.iter().next()?;
        Some(match kind.as_str() {
            "byte" => Self::Byte(integer(value)?),
            "short" => Self::Short(integer(value)?),
            "int" => Self::Int(integer(value)?),
            "long" => Self::Long(value.as_i64()?),
            #[allow(
                clippy::cast_possible_truncation,
                reason = "the writer widened an f32, so narrowing gives it back"
            )]
            "float" => Self::Float(value.as_f64()? as f32),
            "double" => Self::Double(value.as_f64()?),
            "string" => Self::String(value.as_str()?.to_owned()),
            "byte_array" => Self::ByteArray(array(value, integer)?),
            "int_array" => Self::IntArray(array(value, integer)?),
            "long_array" => Self::LongArray(array(value, Value::as_i64)?),
            "list" => Self::List(array(value, Self::from_json)?),
            "compound" => Self::Compound(compound(value)?),
            _ => return None,
        })
    }
}

/// The entries of a JSON object whose values are typed JSON.
fn compound(json: &Value) -> Option<Compound> {
    json.as_object()?
        .iter()
        .map(|(name, value)| Some((name.clone(), Tag::from_json(value)?)))
        .collect()
}

fn integer<T: TryFrom<i64>>(value: &Value) -> Option<T> {
    T::try_from(value.as_i64()?).ok()
}

fn array<T>(value: &Value, item: impl Fn(&Value) -> Option<T>) -> Option<Vec<T>> {
    value.as_array()?.iter().map(item).collect()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn typed_json_keeps_every_type() {
        let text = json!({"compound": {
            "a": {"byte": -1}, "b": {"short": 2}, "c": {"int": 3}, "d": {"long": 4},
            "e": {"float": 0.5}, "f": {"double": 1.5}, "g": {"string": "x"},
            "h": {"byte_array": [1]}, "i": {"int_array": [2]}, "j": {"long_array": [3]},
            "k": {"list": [{"int": 1}]}
        }});
        let Some(Tag::Compound(c)) = Tag::from_json(&text) else {
            panic!("not a compound");
        };
        assert_eq!(c.len(), 11);
        assert_eq!(c["a"], Tag::Byte(-1));
        assert_eq!(c["d"], Tag::Long(4));
        assert_eq!(c["k"], Tag::List(vec![Tag::Int(1)]));
    }

    #[test]
    fn a_number_that_does_not_fit_is_refused() {
        assert_eq!(Tag::from_json(&json!({"byte": 200})), None);
        assert_eq!(Tag::from_json(&json!(1)), None);
    }
}
