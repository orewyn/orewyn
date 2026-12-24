//! The response of a plugin to an HTTP request: any bytes.
#![no_main]

use libfuzzer_sys::fuzz_target;
use orewyn_shared::world::http::Response;

fuzz_target!(|data: &[u8]| {
    if let Some(response) = orewyn_shared::world::db::decode::<Response>(data) {
        let _ = response.refusal();
    }
});
