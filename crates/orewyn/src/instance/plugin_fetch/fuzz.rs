//! The answer of a server to the request of a plugin, on anything, for the fuzz target
//! and the property test.

use reqwest::Url;

use super::send::{read, redirected};

/// Reads an answer as the sender of the plugins' requests does: where it redirects to,
/// and what the plugin is told.
pub fn fetched_answer(status: u16, headers: &str, body: &[u8]) {
    let mut answer = hyper::Response::builder().status(status);
    for (name, value) in headers.lines().filter_map(|line| line.split_once(':')) {
        answer = answer.header(name, value.trim_start());
    }
    let (Ok(answer), Ok(url)) = (
        answer.body(body.to_vec()),
        Url::parse("https://example.invalid/a/b?c"),
    ) else {
        return;
    };
    let answer = reqwest::Response::from(answer);
    let _ = redirected(&url, &answer);
    if let Ok(runtime) = tokio::runtime::Builder::new_current_thread().build() {
        let _ = runtime.block_on(read(answer));
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::fetched_answer;

    proptest! {
        #[test]
        fn any_answer_is_read_or_refused(
            status in 100_u16..600,
            headers in any::<String>(),
            location in "[ -~]{0,60}",
            body in proptest::collection::vec(any::<u8>(), 0..256),
        ) {
            fetched_answer(status, &headers, &body);
            fetched_answer(302, &format!("location: {location}\n{headers}"), &body);
        }
    }
}
