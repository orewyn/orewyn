//! What a start without plugins allocates when the prepared data file is there. Time depends
//! on the machine, so this stands for it: a start that parses a vanilla file again, or reads
//! the whole prepared file for one table, allocates more.

use std::path::Path;

use orewyn::config::Config;
use orewyn::instance::Instance;
use stats_alloc::Region;

use super::ALLOC;

/// The allocations and the bytes of a start until the instance listens, on the data folder
/// `data`. An earlier start made the prepared file.
pub(crate) fn of_a_start(data: &Path) -> anyhow::Result<[usize; 2]> {
    let dir = tempfile::tempdir()?;
    let cache = dir.path().join("users.json");
    let text = format!(
        "bind = \"127.0.0.1\"\nport = 0\nonline-mode = false\ndata-dir = {data:?}\n\
         user-cache-file = {cache:?}\nplugins.dir = {:?}\n\
         [worlds.\"orewyn:world\"]\nstorage = \"vanilla:anvil\"\npath = {:?}\n",
        dir.path().join("plugins"),
        dir.path().join("world"),
    );
    let config = Config::from_toml(&text)?;
    let runtime = tokio::runtime::Runtime::new()?;
    runtime.block_on(async {
        Instance::start(&config).await?.shutdown().await;
        let region = Region::new(ALLOC);
        let instance = Instance::start(&config).await?;
        let change = region.change();
        instance.shutdown().await;
        Ok([change.allocations, change.bytes_allocated])
    })
}
