//! A management client's handshake and messages, on anything, for the fuzz targets and
//! the property tests.

use crate::clock::SystemClock;
use std::sync::Arc;
use std::time::Duration;

use serde_json::Value;
use tokio_tungstenite::tungstenite::handshake::server::{Request, Response};

use super::handshake::Rules;
use super::{Control, Links, dispatch, served::served};
use crate::model::access::Access;
use crate::model::edge_channel;
use crate::net::jsonrpc::{Call, Item, Message, read};

/// The headers that the handshake reads.
const HEADERS: [&str; 3] = ["authorization", "sec-websocket-protocol", "origin"];

/// Checks the handshake of a request to `uri`, with one line of `headers` for each of
/// `Authorization`, `Sec-WebSocket-Protocol` and `Origin`; whether it was accepted.
pub fn management_handshake(uri: &str, headers: &str, locked: bool) -> bool {
    let rules = Rules {
        secret: "s".repeat(40),
        allowed_origins: vec!["https://panel.example".to_owned()],
    };
    let mut request = Request::builder().uri(uri);
    for (name, value) in HEADERS.iter().zip(headers.lines()) {
        request = request.header(*name, value);
    }
    let Ok(request) = request.body(()) else {
        return false;
    };
    rules
        .answer(&request, Response::new(()), locked, &mut None)
        .is_ok()
}

/// Runs the calls of the message `text` on an instance whose kernel is gone, so that
/// each method reads its parameters and then gets no answer.
pub fn management_message(text: &str) {
    let calls = match read(text) {
        Message::Single(item) => vec![item],
        Message::Batch(items) => items,
        Message::Close => return,
    };
    for item in calls {
        if let Item::Call(call) = item {
            run(call);
        }
    }
}

/// Calls the method at `index` of the table with `params`.
pub fn management_call(index: usize, params: &str) {
    let all: Vec<_> = served(true).collect();
    let Some(method) = all.get(index % all.len().max(1)) else {
        return;
    };
    run(Call {
        id: None,
        method: method.name.to_owned(),
        written: method.name.to_owned(),
        params: serde_json::from_str::<Value>(params).ok(),
    });
}

fn run(call: Call) {
    let (kernel, events) = edge_channel(1, 1, Duration::ZERO);
    drop(events);
    let control = Arc::new(Control::new(0, Arc::new(SystemClock)));
    control.set_started();
    let links = Links {
        kernel,
        access: Arc::new(Access::default()),
        control,
        front: true,
        follow: crate::instance::logging::follow::Follow::default(),
    };
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build();
    if let Ok(runtime) = runtime {
        let _ = runtime.block_on(dispatch::run(&links, call));
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::{management_call, management_handshake, management_message};

    proptest! {
        #[test]
        fn any_handshake_is_accepted_or_refused(
            uri in any::<String>(),
            headers in "(Bearer |minecraft-v1,)?[ -~\n]{0,120}",
            locked in any::<bool>(),
        ) {
            management_handshake(&uri, &headers, locked);
            management_handshake("/", &headers, locked);
        }
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(512))]

        #[test]
        fn any_message_and_parameters_are_run_or_refused(
            text in any::<String>(),
            index in any::<usize>(),
            value in r#"-?[0-9]{1,19}|"[-:TZ+.0-9a-z]{0,30}"|true|null|\{\}|\[\{\}\]"#,
            key in "uuid|name|id|player|ip|expires|permissionLevel|key|value|type|message|literal",
        ) {
            management_message(&text);
            management_call(index, &text);
            for params in [
                format!("[{value}]"),
                format!(r#"[[{{"{key}":{value}}}]]"#),
                format!(r#"[{{"{key}":{value},"player":{{"name":"a"}},"expires":{value}}}]"#),
            ] {
                management_call(index, &params);
            }
        }
    }
}
