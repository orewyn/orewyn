//! Reading the parameters of a method, with the errors that vanilla sends. A
//! method takes no parameter or one, by position or by name.

use crate::net::jsonrpc::RpcError;
use serde_json::Value;

use super::schema::Schema;

/// The parameter of a method, or `None` for a method without one.
pub(super) fn read(
    param: Option<(&str, Schema)>,
    sent: Option<Value>,
) -> Result<Option<Value>, RpcError> {
    let Some((name, schema)) = param else {
        return match sent {
            None => Ok(None),
            Some(Value::Array(a)) if a.is_empty() => Ok(None),
            Some(_) => Err(RpcError::invalid_params(
                "Expected no params, or an empty array",
            )),
        };
    };
    let value = match sent {
        Some(Value::Array(a)) => {
            let Ok([value]) = <[Value; 1]>::try_from(a) else {
                let data = "Expected exactly one element in the params array";
                return Err(RpcError::invalid_params(data));
            };
            value
        }
        Some(Value::Object(mut named)) => named.remove(name).ok_or_else(|| {
            RpcError::invalid_params(format!(
                "Params passed by-name, but expected param [{name}] does not exist"
            ))
        })?,
        _ => {
            return Err(RpcError::invalid_params(
                "Expected params as array or named",
            ));
        }
    };
    check(schema, &value)?;
    Ok(Some(value))
}

fn check(schema: Schema, value: &Value) -> Result<(), RpcError> {
    let (ok, what) = match schema {
        Schema::Bool => (value.is_boolean(), "a boolean"),
        Schema::Int => (value.is_i64(), "a number"),
        Schema::String | Schema::Difficulty | Schema::GameMode | Schema::LogLevel => {
            (value.is_string(), "a string")
        }
        Schema::Array(items) => match value.as_array() {
            Some(all) => return all.iter().try_for_each(|v| check(*items, v)),
            None => (false, "a json array"),
        },
        // Only fields of a component have these.
        Schema::RuleType | Schema::RuleValue | Schema::PluginState | Schema::Weather => {
            (true, "a value")
        }
        // The handler reads the fields.
        Schema::Component(_) | Schema::Object => (value.is_object(), "a JSON object"),
    };
    if ok {
        Ok(())
    } else {
        Err(RpcError::invalid_params(format!("Not {what}: {value}")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn data(sent: Option<Value>) -> String {
        let flush = Some(("flush", Schema::Bool));
        read(flush, sent).unwrap_err().data.unwrap()
    }

    #[test]
    fn one_parameter_by_position_or_name() {
        let flush = Some(("flush", Schema::Bool));
        for sent in [json!([true]), json!({ "flush": true })] {
            assert_eq!(read(flush, Some(sent)).unwrap(), Some(json!(true)));
        }
    }

    #[test]
    fn the_errors_are_vanillas() {
        assert_eq!(data(None), "Expected params as array or named");
        assert_eq!(data(Some(json!(["x"]))), "Not a boolean: \"x\"");
        assert_eq!(
            data(Some(json!({ "x": 1 }))),
            "Params passed by-name, but expected param [flush] does not exist"
        );
        assert_eq!(
            data(Some(json!([true, false]))),
            "Expected exactly one element in the params array"
        );
    }
}
