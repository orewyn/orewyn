//! The way in for the fuzz targets (`test/fuzz`) to readers that have no public API.
//!
//! test surface: the fuzz targets call these.

use std::future::Future as _;
use std::path::Path;
use std::pin::pin;
use std::task::{Context, Poll, Waker};

use crate::instance::{data_packs as packs_of, functions, game_tests, rcon};
use crate::model::GameTests as _;

pub use crate::instance::management::fuzz::{
    management_call, management_handshake, management_message,
};
pub use crate::instance::plugin_fetch::fuzz::fetched_answer;
pub use crate::instance::plugin_http::fuzz::{http_request, plugin_response};

/// Reads `text` as the processor list of a data pack; whether it was taken.
#[must_use]
pub fn processor_list(text: &str) -> bool {
    crate::vanilla::worldgen::features::processor_fuzz::processor_list(text)
}

/// Reads `bytes` as the packets of an RCON client, up to the first that is
/// refused.
pub fn rcon_packets(mut bytes: &[u8]) {
    let mut context = Context::from_waker(Waker::noop());
    // A slice never makes a read wait, so one poll ends it.
    while pin!(rcon::protocol::read(&mut bytes))
        .poll(&mut context)
        .map(|packet| packet.is_ok())
        == Poll::Ready(true)
    {}
}

/// Reads `text` as a template pool and as a template of a data pack, as a
/// jigsaw block does.
pub fn jigsaw_pack_file(text: &str) {
    crate::vanilla::worldgen::structure::read_text(text);
}

/// Reads the data packs of the world folder `world` as an instance does: its functions and
/// function tags, then the test instance `test` with its environment and structure, and
/// the structure `structure`.
pub fn data_packs(world: &Path, test: &str, structure: &str) {
    let packs = packs_of::open(world);
    drop(functions::read(&packs));
    let tests = game_tests::of_world(world.to_owned(), packs);
    drop(tests.find(test));
    drop(tests.structure(structure));
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::{data_packs, rcon_packets};

    proptest! {
        #[test]
        fn any_bytes_are_rcon_packets_or_an_error(
            bytes in proptest::collection::vec(any::<u8>(), 0..256),
            length in 0..32_i32,
        ) {
            rcon_packets(&bytes);
            rcon_packets(&[&length.to_le_bytes()[..], &bytes].concat());
        }
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(64))]

        #[test]
        fn any_data_pack_files_are_read_or_left_out(
            text in proptest::collection::vec(any::<u8>(), 0..256),
            value in r#"-?[0-9]{1,19}|"[a-z_:#]{0,30}"|\[\]|\{\}|\[\{\}\]|null"#,
            key in "type|values|environment|max_ticks|structure",
        ) {
            let Ok(world) = tempfile::tempdir() else {
                return Err(TestCaseError::fail("no temporary folder"));
            };
            let meta = world.path().join("datapacks/p/pack.mcmeta");
            let pack = world.path().join("datapacks/p/data/fuzz");
            let json = format!(r#"{{"type":"minecraft:block_based","environment":"fuzz:e","structure":"fuzz:s","max_ticks":1,"{key}":{value}}}"#);
            for (file, bytes) in [
                ("function/f.mcfunction", text.as_slice()),
                ("tags/function/g.json", json.as_bytes()),
                ("test_instance/t.json", json.as_bytes()),
                ("test_environment/e.json", &text),
                ("structure/s.nbt", &text),
            ] {
                let path = pack.join(file);
                let made = path.parent().map(std::fs::create_dir_all);
                prop_assert!(made.is_some_and(|m| m.is_ok()) && std::fs::write(path, bytes).is_ok());
            }
            let written = std::fs::write(meta, r#"{"pack":{"description":"f"}}"#);
            prop_assert!(written.is_ok());
            data_packs(world.path(), "fuzz:t", "fuzz:s");
        }
    }
}
