//! Reading JSON-RPC 2.0 messages as the vanilla management server reads them
//! ([ADR-0253](../../../../docs/adr/ADR-0253-the-management-protocol.md)). Only the
//! wire shapes live here: which methods exist is the business of the caller.

mod name;
#[cfg(test)]
mod tests;

use serde_json::{Map, Value, json};

pub use name::method_name;

/// Most requests in one batch.
pub const MAX_BATCH: usize = 64;

/// A JSON-RPC error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RpcError {
    /// The code of the specification.
    pub code: i32,
    /// What the specification calls it.
    pub message: &'static str,
    /// What was wrong.
    pub data: Option<String>,
}

impl RpcError {
    const fn new(code: i32, message: &'static str, data: Option<String>) -> Self {
        Self {
            code,
            message,
            data,
        }
    }

    /// The text is not JSON.
    #[must_use]
    pub const fn parse(data: String) -> Self {
        Self::new(-32700, "Parse error", Some(data))
    }

    /// The JSON is not a request.
    #[must_use]
    pub const fn invalid_request(data: Option<String>) -> Self {
        Self::new(-32600, "Invalid Request", data)
    }

    /// There is no such method.
    #[must_use]
    pub fn method_not_found(method: &str) -> Self {
        let data = format!("Method not found: {method}");
        Self::new(-32601, "Method not found", Some(data))
    }

    /// The method does not take these parameters.
    #[must_use]
    pub fn invalid_params(data: impl Into<String>) -> Self {
        Self::new(-32602, "Invalid params", Some(data.into()))
    }

    /// The method failed.
    #[must_use]
    pub fn internal(data: impl Into<String>) -> Self {
        Self::new(-32603, "Internal error", Some(data.into()))
    }
}

/// The response to the request with `id`.
#[must_use]
pub fn response(id: &Value, outcome: Result<Value, RpcError>) -> Value {
    match outcome {
        Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
        Err(e) => {
            let mut error = json!({ "code": e.code, "message": e.message });
            if let (Some(data), Some(map)) = (e.data, error.as_object_mut()) {
                map.insert("data".to_owned(), Value::String(data));
            }
            json!({ "jsonrpc": "2.0", "id": id, "error": error })
        }
    }
}

/// A request to run.
#[derive(Debug, Clone, PartialEq)]
pub struct Call {
    /// `None` for a notification, which gets no response.
    pub id: Option<Value>,
    /// The method with its namespace.
    pub method: String,
    /// The method as the client wrote it.
    pub written: String,
    /// The parameters as sent.
    pub params: Option<Value>,
}

/// What one element of a message asks for.
#[derive(Debug, Clone, PartialEq)]
pub enum Item {
    /// Run a method.
    Call(Call),
    /// Send this response back.
    Answer(Value),
    /// Do nothing.
    Silent,
}

/// What one message asks for.
#[derive(Debug, Clone, PartialEq)]
pub enum Message {
    /// One request, answered by one object.
    Single(Item),
    /// A batch, answered by one array.
    Batch(Vec<Item>),
    /// A batch with something else than objects: vanilla closes the connection.
    Close,
}

/// Reads the text of one WebSocket message.
#[must_use]
pub fn read(text: &str) -> Message {
    let value: Value = match serde_json::from_str(text) {
        Ok(value) => value,
        Err(e) if !bare_word(text) => return failed(RpcError::parse(e.to_string())),
        // Vanilla reads a bare word as a string, which is no request.
        Err(_) => return failed(RpcError::invalid_request(None)),
    };
    match value {
        Value::Object(object) => Message::Single(item(object)),
        Value::Array(all) if all.len() > MAX_BATCH => {
            let data = format!("A batch holds at most {MAX_BATCH} requests");
            failed(RpcError::invalid_request(Some(data)))
        }
        Value::Array(all) => {
            let items = all.into_iter().map(|v| match v {
                Value::Object(object) => Some(item(object)),
                _ => None,
            });
            items
                .collect::<Option<_>>()
                .map_or(Message::Close, Message::Batch)
        }
        _ => failed(RpcError::invalid_request(None)),
    }
}

/// Nothing, or one word without the marks of JSON.
fn bare_word(text: &str) -> bool {
    !text
        .trim()
        .contains(|c: char| c.is_whitespace() || "{}[]\",:".contains(c))
}

fn failed(error: RpcError) -> Message {
    Message::Single(refused(&Value::Null, error))
}

fn refused(id: &Value, error: RpcError) -> Item {
    Item::Answer(response(id, Err(error)))
}

/// Strings, numbers and `null` name a request.
const fn is_id(id: &Value) -> bool {
    matches!(id, Value::String(_) | Value::Number(_) | Value::Null)
}

fn item(mut object: Map<String, Value>) -> Item {
    let id = object.remove("id");
    let method = object.remove("method");
    let result = object.contains_key("result");
    let error = object.contains_key("error");
    let echo = id.clone().filter(is_id).unwrap_or(Value::Null);
    match method {
        Some(method) if !result && !error => call(id, method, object.remove("params")),
        // A response to a request of ours; none is outstanding.
        None if result != error && (error || id.is_some()) => Item::Silent,
        _ => refused(&echo, RpcError::invalid_request(None)),
    }
}

fn call(id: Option<Value>, method: Value, params: Option<Value>) -> Item {
    if id.as_ref().is_some_and(|id| !is_id(id)) {
        let data = "Invalid request id - only String, Number and NULL supported";
        return refused(
            &Value::Null,
            RpcError::invalid_request(Some(data.to_owned())),
        );
    }
    let written = match method {
        Value::String(s) => s,
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => n.to_string(),
        _ => {
            let data = "Unknown error handling request - check server logs for stack trace";
            return refused(&Value::Null, RpcError::internal(data));
        }
    };
    match method_name(&written) {
        Some(method) => Item::Call(Call {
            id,
            method,
            written,
            params,
        }),
        // A notification gets no response, not even an error.
        None => id.map_or(Item::Silent, |id| {
            let data = format!("Failed to parse method value: {written}");
            refused(&id, RpcError::invalid_request(Some(data)))
        }),
    }
}
