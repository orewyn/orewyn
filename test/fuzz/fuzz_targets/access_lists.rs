//! The access lists: `ops.json`, `whitelist.json`, `banned-players.json` and
//! `banned-ips.json`. Any bytes are lists or an error, never a panic.
#![no_main]

use std::net::{IpAddr, Ipv4Addr};
use std::sync::Arc;

use libfuzzer_sys::fuzz_target;
use orewyn::model::access::{Access, AccessFiles};
use orewyn::model::{ListCall, LiveSettings};
use orewyn_fuzz::{put, scratch};
use uuid::Uuid;

const FILES: [&str; 4] = [
    "ops.json",
    "whitelist.json",
    "banned-players.json",
    "banned-ips.json",
];

// The first byte says which of the four files the rest is.
fuzz_target!(|data: &[u8]| {
    let Some((&kind, rest)) = data.split_first() else {
        return;
    };
    let Some(file) = FILES.get(usize::from(kind) % FILES.len()) else {
        return;
    };
    let root = scratch("access-lists");
    put(&root, file, rest);
    let [ops, whitelist, banned_players, banned_ips] = FILES.map(|f| root.join(f));
    let files = AccessFiles {
        ops,
        whitelist,
        banned_players,
        banned_ips,
    };
    let Ok(access) = Access::load(files, Arc::new(LiveSettings::default())) else {
        return;
    };
    let _ = access.refusal(Uuid::nil(), IpAddr::V4(Ipv4Addr::LOCALHOST));
    let _ = access.edit_allowlist(ListCall::Get);
    let _ = access.edit_operators(ListCall::Get);
    let _ = access.edit_bans(ListCall::Get);
    let _ = access.edit_ip_bans(ListCall::Get);
});
