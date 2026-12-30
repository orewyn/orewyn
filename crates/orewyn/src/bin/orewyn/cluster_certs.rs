//! `orewyn certs`: makes the certificates of a cluster.

use std::collections::BTreeSet;
use std::path::PathBuf;

use anyhow::{Context as _, bail};
use orewyn::clock::SystemClock;
use orewyn::net::link::{InstanceName, Role, certs};

const USAGE: &str = "usage: orewyn certs <dir> [--proxy <name>]... [--game <name>]... [--service <name>]... [--revoke <name>]... [--days <n>]";

/// How long an instance certificate is valid unless `--days` says otherwise.
const DAYS: u64 = 365;
/// The life of the CA, so no certificate may have more.
const MAX_DAYS: u64 = 3650;

/// Revokes each `--revoke` instance, or makes the CA in the directory if it
/// has none, then makes one certificate for each named instance. Every argument is checked before anything is written; a
/// file that exists already stops the run at its instance.
#[allow(
    clippy::print_stdout,
    reason = "the files made are the output of this command"
)]
pub(crate) fn run(mut args: impl Iterator<Item = String>) -> anyhow::Result<()> {
    let mut dir = None;
    let mut instances: Vec<(InstanceName, Role)> = Vec::new();
    let mut days = DAYS;
    let mut revoked: Vec<InstanceName> = Vec::new();
    while let Some(a) = args.next() {
        let mut value = || args.next().context(USAGE);
        match a.as_str() {
            "--proxy" => instances.push((value()?.parse()?, Role::Proxy)),
            "--game" => instances.push((value()?.parse()?, Role::Game)),
            "--service" => instances.push((value()?.parse()?, Role::Service)),
            "--revoke" => revoked.push(value()?.parse()?),
            "--days" => days = value()?.parse().context("--days needs a number")?,
            _ if dir.is_none() && !a.starts_with('-') => dir = Some(PathBuf::from(a)),
            _ => bail!(USAGE),
        }
    }
    let dir = dir.context(USAGE)?;
    if !(1..=MAX_DAYS).contains(&days) {
        bail!("--days needs 1 to {MAX_DAYS}");
    }
    let mut names = BTreeSet::new();
    for (name, _) in &instances {
        if name.as_str() == "ca" || !names.insert(name) {
            bail!("instance names must differ from each other and from `ca`: {name}");
        }
    }
    for name in &revoked {
        certs::revoke(&dir, name, &SystemClock)?;
        println!("revoked the certificate of {name}: copy crl.pem to every instance");
    }
    // A revocation is for a cluster that exists, so it makes no CA.
    if revoked.is_empty() && certs::create_ca(&dir, &SystemClock)? {
        println!("made the cluster CA: ca.pem and ca.key (keep ca.key off the instances)");
    }
    for (name, role) in instances {
        certs::issue(&dir, &name, role, days, &SystemClock)?;
        println!(
            "made {name}.pem and {name}.key for the {} instance {name}, valid {days} days",
            role.as_str()
        );
    }
    Ok(())
}
