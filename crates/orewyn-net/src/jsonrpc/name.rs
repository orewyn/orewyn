//! Method names are vanilla identifiers: `server/status` means
//! `minecraft:server/status`.

const NAMESPACE: &str = "minecraft";

fn plain(c: char) -> bool {
    c.is_ascii_lowercase() || c.is_ascii_digit() || "_.-".contains(c)
}

/// The name with its namespace, or `None` when `written` is no identifier.
#[must_use]
pub fn method_name(written: &str) -> Option<String> {
    let (namespace, path) = written.split_once(':').unwrap_or(("", written));
    let namespace = if namespace.is_empty() {
        NAMESPACE
    } else {
        namespace
    };
    let valid = namespace.chars().all(plain) && path.chars().all(|c| plain(c) || c == '/');
    valid.then(|| format!("{namespace}:{path}"))
}
