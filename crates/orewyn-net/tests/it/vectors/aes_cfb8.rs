//! The AES-128/CFB8 packet cipher against the CFB8 vectors of NIST's
//! Cryptographic Algorithm Validation Program. Wycheproof has none for CFB8.
//! The files are copies from NIST's `KAT_AES.zip` and `aesmmt.zip`, byte for
//! byte. The cipher takes 128-bit keys only, so the files of 192 and 256 bits
//! are left out.

use std::collections::BTreeMap;

use orewyn_net::cipher::pair;
use orewyn_net::{StreamKey, StreamKeys};

use super::hex;

const FILES: [&str; 5] = [
    include_str!("../../vectors/nist-cfb8/CFB8GFSbox128.rsp"),
    include_str!("../../vectors/nist-cfb8/CFB8KeySbox128.rsp"),
    include_str!("../../vectors/nist-cfb8/CFB8MMT128.rsp"),
    include_str!("../../vectors/nist-cfb8/CFB8VarKey128.rsp"),
    include_str!("../../vectors/nist-cfb8/CFB8VarTxt128.rsp"),
];

/// Runs one record both ways, in one piece and byte by byte: a connection
/// encrypts what arrives, however it is cut.
fn check(record: &BTreeMap<&str, Vec<u8>>) {
    let key = StreamKey {
        key: record["KEY"].as_slice().try_into().unwrap(),
        iv: record["IV"].as_slice().try_into().unwrap(),
    };
    let keys = StreamKeys {
        outbound: key.clone(),
        inbound: key,
    };
    let (plain, sealed) = (&record["PLAINTEXT"], &record["CIPHERTEXT"]);
    for step in [plain.len(), 1] {
        let (mut encrypt, mut decrypt) = pair(&keys);
        let mut out = plain.clone();
        out.chunks_mut(step).for_each(|part| encrypt.apply(part));
        assert_eq!(&out, sealed, "encrypt, key {:02x?}", record["KEY"]);
        let mut back = sealed.clone();
        back.chunks_mut(step).for_each(|part| decrypt.apply(part));
        assert_eq!(&back, plain, "decrypt, key {:02x?}", record["KEY"]);
    }
}

#[test]
fn the_packet_cipher_matches_the_nist_vectors() {
    let mut records = 0;
    for file in FILES {
        // Records are blocks of `NAME = hex` lines between blank lines.
        for block in file.replace('\r', "").split("\n\n") {
            let record: BTreeMap<&str, Vec<u8>> = block
                .lines()
                .filter_map(|line| line.split_once(" = "))
                .filter(|(name, _)| *name != "COUNT")
                .map(|(name, value)| (name, hex(value)))
                .collect();
            if !record.is_empty() {
                check(&record);
                records += 1;
            }
        }
    }
    assert!(records > 500, "only {records} records read");
}
