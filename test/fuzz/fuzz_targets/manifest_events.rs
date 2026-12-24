//! The `[events]` table of a manifest, with plugin-defined events: any text
//! parses or fails with an error, never panics.
#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|text: &str| {
    let body = format!(
        "id = \"f:z\"\nversion = \"1.0.0\"\nkind = \"extension\"\n[events.defines.\"f:z/e\"]\n{text}"
    );
    let _ = orewyn::plugin::Manifest::parse(&body);
    let body = format!(
        "id = \"f:z\"\nversion = \"1.0.0\"\nkind = \"extension\"\n[events.\"orewyn:status/ping\"]\n{text}"
    );
    let _ = orewyn::plugin::Manifest::parse(&body);
});
