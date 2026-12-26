//! What an RCON client sends: any bytes.
#![no_main]

use libfuzzer_sys::fuzz_target;
use orewyn::instance::fuzz::rcon_packets;

fuzz_target!(|data: &[u8]| rcon_packets(data));
