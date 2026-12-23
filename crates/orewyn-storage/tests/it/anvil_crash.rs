//! `kill -9` in the middle of writes leaves every chunk readable.
#![allow(
    missing_docs,
    clippy::unwrap_used,
    clippy::print_stdout,
    reason = "a test file; the child prints to say it started"
)]

use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use std::time::Duration;

use orewyn_protocol::{Nbt, NbtCompound};
use orewyn_storage::anvil::{Compression, RegionFile};

fn nbt(fill: usize, tag: i32) -> Vec<u8> {
    let mut out = Vec::new();
    NbtCompound::new()
        .with("tag", Nbt::Int(tag))
        .with(
            "blob",
            Nbt::ByteArray(vec![i8::try_from(tag % 100).unwrap(); fill]),
        )
        .encode_named("", &mut out);
    out
}

/// Run as a child: rewrites 16 chunks over and over, with sizes that move chunks around.
#[test]
fn writer() {
    let Ok(path) = std::env::var("OREWYN_CRASH_FILE") else {
        return;
    };
    let mut file = RegionFile::open_or_create(std::path::Path::new(&path)).unwrap();
    println!("started");
    for round in 0..=i32::MAX {
        for i in 0..16 {
            let size = 1_000 + usize::try_from((round * 7 + i) % 9).unwrap() * 3_000;
            file.write_chunk(i % 4, i / 4, &nbt(size, round), Compression::Zlib, 1)
                .unwrap();
        }
    }
}

#[test]
fn a_killed_writer_leaves_every_chunk_readable() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("r.0.0.mca");
    for delay in [20, 50, 90, 140] {
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args([this_test("writer").as_str(), "--exact", "--nocapture"])
            .env("OREWYN_CRASH_FILE", &path)
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut out = BufReader::new(child.stdout.take().unwrap());
        let mut line = String::new();
        while !line.contains("started") {
            line.clear();
            assert!(out.read_line(&mut line).unwrap() > 0);
        }
        std::thread::sleep(Duration::from_millis(delay));
        child.kill().unwrap();
        child.wait().unwrap();
        let mut file = RegionFile::open(&path).unwrap();
        for (x, z) in file.chunks() {
            let c = file.read_nbt(x, z).unwrap().unwrap();
            let Some(Nbt::Int(tag)) = c.get("tag") else {
                panic!("chunk ({x}, {z}) has no tag");
            };
            let Some(Nbt::ByteArray(blob)) = c.get("blob") else {
                panic!("chunk ({x}, {z}) has no blob");
            };
            assert!(
                blob.iter().all(|b| i32::from(*b) == tag % 100),
                "chunk ({x}, {z}) is torn"
            );
        }
    }
}

/// The name the test harness knows a test of this module by.
fn this_test(name: &str) -> String {
    let module = module_path!()
        .split_once("::")
        .map_or("", |(_, module)| module);
    format!("{module}::{name}")
}
