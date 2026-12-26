//! What the fuzz targets share: the body of the packet targets and the folders of the file
//! targets.
#![forbid(unsafe_code)]
#![deny(missing_docs)]

/// Defines a fuzz target for the generated `Any` enum of one state and
/// direction. The input is a packet ID as a VarInt, then a body. A body
/// that decodes must encode to bytes that decode and encode to the same
/// bytes. Bytes are compared, not values, because NaN floats are not equal
/// to themselves.
#[macro_export]
macro_rules! packet_target {
    ($any:ty) => {
        libfuzzer_sys::fuzz_target!(|data: &[u8]| {
            let mut input = data;
            let Ok(id) = orewyn::protocol::read_varint(&mut input) else {
                return;
            };
            let Ok(packet) = <$any>::decode(id, input) else {
                return;
            };
            let mut body = Vec::new();
            packet.encode_body(&mut body);
            let again = match <$any>::decode(packet.id(), &body) {
                Ok(again) => again,
                Err(e) => panic!("re-encoded {} does not decode: {e}", packet.name()),
            };
            let mut body_again = Vec::new();
            again.encode_body(&mut body_again);
            assert_eq!(body, body_again, "re-encoding {} changed it", packet.name());
        });
    };
}

/// A folder of this process for the readers that take a path: `orewyn-fuzz-<name>-<pid>`
/// in the temporary folder. It is emptied first, so an input never sees the files of the
/// one before it.
#[must_use]
pub fn scratch(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("orewyn-fuzz-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

/// Writes `bytes` to `file` under `root`, with its folders.
pub fn put(root: &std::path::Path, file: &str, bytes: &[u8]) {
    let path = root.join(file);
    let folder = path.parent().map(std::fs::create_dir_all);
    if folder.is_some_and(|made| made.is_ok()) {
        let _ = std::fs::write(path, bytes);
    }
}
