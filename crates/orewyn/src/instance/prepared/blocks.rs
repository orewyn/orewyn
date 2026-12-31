//! The tables of the reports that the block rules read, each in a section of its own, so that
//! a reader of one decodes no other.

use std::path::Path;

use super::keep;
use super::sections::{BEHAVIOUR, COLLISION, LIGHT, PICKS};
use crate::vanilla::blocks::{self, BlockTables, Data, read_report};
use crate::vanilla::light::LightProps;
use crate::vanilla::physics::CollisionReport;
use crate::vanilla::reports::{BehaviourTable, PickTable};
use crate::version::VERSION_NAME;

/// What `reports/behaviour.json` says.
fn behaviour(data_dir: &Path) -> anyhow::Result<BehaviourTable> {
    keep(data_dir, &BEHAVIOUR, || {
        let version = data_dir.join(VERSION_NAME);
        let parse = BehaviourTable::from_report;
        Ok(read_report(&version, blocks::BEHAVIOUR, parse)?)
    })
}

/// The `picks` of `reports/behaviour.json`.
pub(crate) fn picks(data_dir: &Path) -> anyhow::Result<PickTable> {
    keep(data_dir, &PICKS, || {
        let version = data_dir.join(VERSION_NAME);
        let parse = PickTable::from_report;
        Ok(read_report(&version, blocks::BEHAVIOUR, parse)?)
    })
}

/// What `reports/light.json` says.
pub(crate) fn light(data_dir: &Path) -> anyhow::Result<LightProps> {
    keep(data_dir, &LIGHT, || {
        let version = data_dir.join(VERSION_NAME);
        Ok(read_report(
            &version,
            blocks::LIGHT,
            LightProps::from_report,
        )?)
    })
}

/// What `reports/collision.json` says.
pub(crate) fn collision(data_dir: &Path) -> anyhow::Result<CollisionReport> {
    keep(data_dir, &COLLISION, || {
        let version = data_dir.join(VERSION_NAME);
        let parse = CollisionReport::from_json;
        Ok(read_report(&version, blocks::COLLISION, parse)?)
    })
}

/// The data of the block rules, from the three tables.
pub(crate) fn block_data(data_dir: &Path, tags: &orewyn_datapack::Tags) -> anyhow::Result<Data> {
    let tables = block_tables(data_dir)?;
    Ok(Data::from_tables(
        &data_dir.join(VERSION_NAME),
        tags,
        tables,
    )?)
}

/// The three tables that the block rules read.
pub(crate) fn block_tables(data_dir: &Path) -> anyhow::Result<BlockTables> {
    Ok(BlockTables {
        behaviour: behaviour(data_dir)?,
        light: light(data_dir)?,
        collision: collision(data_dir)?,
    })
}
