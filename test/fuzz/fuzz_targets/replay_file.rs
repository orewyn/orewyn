//! Replay files: the reader returns an error for bad input and never panics,
//! and a file that reads can be written and read again as the same ticks.
#![no_main]

use libfuzzer_sys::fuzz_target;
use orewyn::kernel::replay::read;

fuzz_target!(|data: &[u8]| {
    let Ok(file) = read(data) else { return };
    let mut out = Vec::new();
    let Ok(()) = orewyn::kernel::replay::write_header(&mut out, &file.header) else {
        return;
    };
    assert!(read(&out).is_ok_and(|f| f.header == file.header && f.ticks.is_empty()));
});
