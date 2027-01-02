//! The arguments and output of `orewyn convert`.

use anyhow::{Context as _, bail};
use orewyn::instance::convert::{End, convert};

const USAGE: &str = "usage: orewyn convert --from <storage> <path> --to <storage> <path> \
                     [--dimension <type>] [--config <file>]";

/// Parses the arguments after `convert` and runs the conversion.
#[allow(
    clippy::print_stdout,
    reason = "the report is the output of this command"
)]
pub(crate) fn run(mut args: impl Iterator<Item = String>) -> anyhow::Result<()> {
    let (mut from, mut to, mut config) = (None, None, None);
    let mut dimension = orewyn_shared::world::DimensionType::OVERWORLD.to_owned();
    let next = |args: &mut dyn Iterator<Item = String>| args.next().context(USAGE);
    while let Some(a) = args.next() {
        let end = |args: &mut dyn Iterator<Item = String>| {
            anyhow::Ok(End {
                storage: next(args)?,
                path: next(args)?,
            })
        };
        match a.as_str() {
            "--from" => from = Some(end(&mut args)?),
            "--to" => to = Some(end(&mut args)?),
            "--dimension" => dimension = next(&mut args)?,
            "--config" => config = Some(next(&mut args)?.into()),
            _ => bail!(USAGE),
        }
    }
    let (config, ..) = super::load_config(config)?;
    let report = convert(
        &config,
        &from.context(USAGE)?,
        &to.context(USAGE)?,
        &dimension,
        |p| {
            tracing::info!(
                minecraft.operation.done = p.done,
                minecraft.operation.total = p.total,
                "converting"
            );
        },
    )?;
    orewyn::instance::logging::flush();
    println!(
        "wrote {} chunks, skipped {} that were there already",
        report.written, report.skipped
    );
    for (what, chunks) in report.lost {
        println!("lost: {what} in {chunks} chunks, which the target format cannot hold");
    }
    for what in report.unconverted {
        println!("lost: {what}, which the converter does not carry over");
    }
    Ok(())
}
