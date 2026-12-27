//! The answers that the vanilla server 26.4.1 gave to the same messages.

use serde_json::json;

use super::*;

// `get` chains over indexing, which this crate denies.
fn at<'a>(value: &'a Value, pointer: &str) -> &'a Value {
    value.pointer(pointer).unwrap_or(&Value::Null)
}

fn code(text: &str) -> (Value, i64, Option<String>) {
    let Message::Single(Item::Answer(a)) = read(text) else {
        panic!("{text:?} got no error: {:?}", read(text));
    };
    let data = at(&a, "/error/data").as_str().map(str::to_owned);
    let code = at(&a, "/error/code").as_i64().unwrap();
    (at(&a, "/id").clone(), code, data)
}

#[test]
fn text_that_is_not_json() {
    for text in [
        "{",
        "[",
        "}",
        r#"{"jsonrpc":"2.0",}"#,
        "{} {}",
        "nonsense x",
    ] {
        assert_eq!(code(text).1, -32700, "{text}");
    }
    for text in ["", "  ", "nonsense", "NaN"] {
        assert_eq!(code(text), (Value::Null, -32600, None), "{text}");
    }
}

#[test]
fn json_that_is_not_a_request() {
    for text in ["5", "\"a\"", "null", "true", "{}", r#"{"result":1}"#] {
        assert_eq!(code(text), (Value::Null, -32600, None), "{text}");
    }
    assert_eq!(code(r#"{"id":3}"#), (json!(3), -32600, None));
    let both = r#"{"id":1,"method":"server/status","result":5}"#;
    assert_eq!(code(both), (json!(1), -32600, None));
    assert_eq!(code(r#"{"method":null,"id":1}"#).1, -32603);
    assert_eq!(code(r#"{"method":{},"id":1}"#).1, -32603);
    let (id, c, data) = code(r#"{"method":"server/status","id":{}}"#);
    assert_eq!((id, c), (Value::Null, -32600));
    assert!(data.unwrap().contains("only String, Number and NULL"));
    let (id, c, data) = code(r#"{"method":"Nope","id":1}"#);
    assert_eq!((id, c), (json!(1), -32600));
    assert_eq!(data.as_deref(), Some("Failed to parse method value: Nope"));
}

#[test]
fn responses_and_bad_notifications_are_ignored() {
    for text in [
        r#"{"id":1,"result":5}"#,
        r#"{"error":{}}"#,
        r#"{"method":"No"}"#,
    ] {
        assert_eq!(read(text), Message::Single(Item::Silent), "{text}");
    }
}

#[test]
fn a_request_keeps_its_id_and_gets_a_namespace() {
    for (written, method) in [
        ("server/status", "minecraft:server/status"),
        (":server/status", "minecraft:server/status"),
        ("other:x", "other:x"),
        ("rpc.discover", "minecraft:rpc.discover"),
    ] {
        // No `jsonrpc` member: vanilla does not look at it.
        let text = json!({ "method": written, "id": "a" }).to_string();
        let Message::Single(Item::Call(call)) = read(&text) else {
            panic!("{written}");
        };
        assert_eq!((call.method.as_str(), call.id), (method, Some(json!("a"))));
    }
}

#[test]
fn a_batch() {
    assert_eq!(read("[]"), Message::Batch(Vec::new()));
    assert_eq!(read("[1]"), Message::Close);
    assert_eq!(read("[[]]"), Message::Close);
    let Message::Batch(items) = read(r#"[{},{"method":"a","id":1}]"#) else {
        panic!("not a batch");
    };
    assert_eq!(items.len(), 2);
    let long = Value::Array(vec![json!({}); MAX_BATCH + 1]).to_string();
    assert_eq!(code(&long).1, -32600);
}
