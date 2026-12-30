//! The HTTP listener of the plugins, on any bytes from a client and any response of a
//! plugin, for the fuzz target and the property test.

use crate::clock::SystemClock;
use std::sync::Arc;
use std::time::Duration;

use orewyn_shared::world::http::Response;
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};

use super::connection;
use super::exchange::{Exchange, written};
use crate::model::edge_channel;

/// Serves the bytes of one client on a listener whose kernel is gone, and returns what
/// the client is sent.
#[must_use]
pub fn http_request(bytes: &[u8], local_only: bool) -> Vec<u8> {
    let (link, events) = edge_channel(1, 1, Duration::ZERO);
    drop(events);
    let exchange = Arc::new(Exchange {
        link,
        local_only,
        clock: Arc::new(SystemClock),
    });
    let mut answer = Vec::new();
    let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
    else {
        return answer;
    };
    let (client, server) = tokio::io::duplex(1024);
    runtime.block_on(async {
        // A task of its own, so that a yield lets it read all that was sent.
        let listener = tokio::spawn(connection(server, exchange));
        let (mut read, mut write) = tokio::io::split(client);
        let send = async {
            // The listener may hang up before it has read all of it.
            let _ = write.write_all(bytes).await;
            // A client that has closed its side gets no answer, so the listener reads first.
            tokio::task::yield_now().await;
            let _ = write.shutdown().await;
        };
        let _ = tokio::join!(send, read.read_to_end(&mut answer));
        let _ = listener.await;
    });
    answer
}

/// Writes the response that a plugin gave, as the listener sends it.
pub fn plugin_response(status: u16, headers: &str, body: &[u8]) {
    drop(written(Response {
        status,
        headers: headers
            .lines()
            .filter_map(|line| line.split_once(':'))
            .map(|(name, value)| (name.to_owned(), value.to_owned()))
            .collect(),
        body: body.to_vec(),
    }));
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::{http_request, plugin_response};

    #[test]
    fn a_request_without_a_kernel_is_unavailable() {
        let answer = http_request(b"GET /a/b HTTP/1.1\r\nHost: localhost\r\n\r\n", true);
        assert!(answer.starts_with(b"HTTP/1.1 503"), "{answer:?}");
    }

    proptest! {
        #[test]
        fn any_request_and_response_are_served_or_refused(
            bytes in proptest::collection::vec(any::<u8>(), 0..256),
            head in "(GET|POST|PUT) /[!-~]{0,20} HTTP/1\\.[01]\r\n((Host|Content-Length|Transfer-Encoding|x): [ -~]{0,20}\r\n){0,4}\r\n",
            local_only in any::<bool>(),
            status in any::<u16>(),
            headers in any::<String>(),
        ) {
            let _ = http_request(&bytes, local_only);
            let _ = http_request(&[head.as_bytes(), &bytes].concat(), local_only);
            plugin_response(status, &headers, &bytes);
        }
    }
}
