use std::fs;

use anyhow::ensure;

use super::*;
use crate::{files, workspace_root};

/// A copy of the schema, the list and the events, with `packet` added to the play packets.
fn problems_with(packet: &str) -> Result<Vec<String>> {
    let real = workspace_root();
    let copy = tempfile::tempdir()?;
    let root = copy.path();
    files::copy_dir(&real.join("schema/java"), &root.join("schema/java"))?;
    fs::create_dir_all(root.join("wit/orewyn/player"))?;
    fs::copy(real.join(EVENTS), root.join(EVENTS))?;
    let added = format!("state = \"play\"\n{packet}");
    fs::write(root.join("schema/java/play/zz_added.toml"), added)?;
    let mut problems = Vec::new();
    check(root, &mut problems)?;
    Ok(problems)
}

fn packet(field: &str) -> String {
    format!(
        "[[packet]]\nname = \"minecraft:added\"\ndirection = \"serverbound\"\nid = 0x7f\n\
         versions = [0, 100000]\nfields = [{{ name = \"added\", type = \"{field}\" }}]\n"
    )
}

#[test]
fn a_new_packet_with_text_that_is_not_listed_fails() -> Result<()> {
    for field in ["string(16)", "option(text)", "array(UntrustedItemStack, 4)"] {
        let problems = problems_with(&packet(field))?;
        ensure!(problems.len() == 1, "{field}: {problems:?}");
        ensure!(problems[0].contains("minecraft:added"), "{problems:?}");
    }
    Ok(())
}

#[test]
fn the_listed_packets_and_a_new_one_with_numbers_pass() -> Result<()> {
    let problems = problems_with(&packet("varint"))?;
    ensure!(problems.is_empty(), "{problems:?}");
    Ok(())
}
