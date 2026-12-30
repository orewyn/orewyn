//! `kill -9` in the middle of writes leaves every chunk readable, in both region formats.
#![allow(missing_docs, reason = "a test file")]

use crate::common::clock;
use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use std::time::Duration;

use orewyn::protocol::{Nbt, NbtCompound};
use orewyn::storage::anvil::{
    Compression, LinearRegion, RegionContainer, RegionFile, RegionFormat,
};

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

fn open(path: &std::path::Path, create: bool) -> Box<dyn RegionContainer> {
    if path
        .extension()
        .is_some_and(|e| e == LinearRegion::FORMAT.extension)
    {
        Box::new(LinearRegion::open(path, create).unwrap())
    } else if create {
        Box::new(RegionFile::open_or_create(path).unwrap())
    } else {
        Box::new(RegionFile::open(path).unwrap())
    }
}

/// Run as a child: rewrites 16 chunks over and over, with sizes that move chunks around.
#[test]
fn writer() {
    let Ok(path) = std::env::var("OREWYN_CRASH_FILE") else {
        return;
    };
    let mut file = open(std::path::Path::new(&path), true);
    for round in 0..=i32::MAX {
        for i in 0..16 {
            let size = 1_000 + usize::try_from((round * 7 + i) % 9).unwrap() * 3_000;
            let bytes = nbt(size, round);
            file.write_chunks(&[(i % 4, i / 4, &bytes)], Compression::Zlib, 1)
                .unwrap();
            // Only now is there a file to kill the writer over: Linear creates none on open.
            if (round, i) == (0, 0) {
                println!("started");
            }
        }
    }
}

#[test]
fn a_killed_writer_leaves_every_chunk_readable() {
    for format in [RegionFile::FORMAT, LinearRegion::FORMAT] {
        kill_writers(format);
    }
}

fn kill_writers(format: RegionFormat) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(format!("r.0.0.{}", format.extension));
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
        clock::blocking::sleep(Duration::from_millis(delay));
        child.kill().unwrap();
        child.wait().unwrap();
        let mut file = open(&path, false);
        for (x, z) in file.chunks().unwrap() {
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
