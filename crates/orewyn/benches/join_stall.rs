//! Benchmark: what a join costs the other clients of its I/O thread. The instance runs on a
//! runtime with one thread. One player pings it while another joins and takes the chunks of
//! view distance 16, whose frames are built for that player. The numbers are the round trips
//! of the pings. Run with `cargo bench -p orewyn --features testclient --bench join_stall`
//! after `cargo xtask plugins`.

mod common;

use std::fmt::Write as _;
use std::io::Write as _;
use std::time::{Duration, Instant};

use common::{package_bytes, temp};
use orewyn::config::Config;
use orewyn::instance::Instance;
use orewyn::plugin::manifests_from_wasm;
use orewyn::tools::testclient::TestClient;

const JOINS: usize = 5;
/// The chunks of the join: most of the 33 by 33 of view distance 16.
const CHUNKS: usize = 900;

fn config() -> anyhow::Result<Config> {
    let dir = temp("join-stall");
    let bytes = package_bytes("orewyn_test_flat");
    let mut tables = String::new();
    for manifest in manifests_from_wasm(&bytes)? {
        let approved: Vec<_> = manifest.permissions.request.iter().collect();
        let id = manifest.id;
        writeln!(
            tables,
            "[plugins.\"{id}\"]\npermissions = {{ approved = {approved:?} }}"
        )?;
    }
    std::fs::write(dir.join("flat.wasm"), bytes)?;
    let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla");
    let text = format!(
        "bind = \"127.0.0.1\"\nport = 0\nonline-mode = false\ndata-dir = {data:?}\n\
         [worlds]\nview-distance = 16\n[worlds.\"orewyn:world\"]\ngenerator = \"test:flat\"\n\
         [plugins]\ndir = {:?}\ncache-dir = \"\"\n{tables}",
        dir.display().to_string(),
    );
    Ok(Config::from_toml(&text)?)
}

async fn player(instance: &Instance, name: &str, view: Option<i8>) -> anyhow::Result<TestClient> {
    let mut client = TestClient::connect(instance.local_addr()).await?;
    client.login(name, |_, _| {}).await?;
    client.configure(None).await?;
    if let Some(chunks) = view {
        client.set_view_distance(chunks).await?;
    }
    client.join().await?;
    Ok(client)
}

/// The round trips of the pings of one player while another joins.
async fn a_join(instance: &Instance) -> anyhow::Result<Vec<Duration>> {
    let mut other = player(instance, "Ann", Some(2)).await?;
    other.wait_for_chunks(9, Duration::from_secs(30)).await?;
    // The instance has settled: what is left is the join.
    tokio::time::sleep(Duration::from_secs(2)).await;
    let joining = async {
        let mut joiner = player(instance, "Ben", None).await?;
        joiner.set_chunk_rate(64.0);
        let all = joiner.wait_for_chunks(CHUNKS, Duration::from_secs(60));
        anyhow::ensure!(all.await?, "the chunks did not arrive");
        Ok(())
    };
    tokio::pin!(joining);
    let mut trips = Vec::new();
    loop {
        let sent = Instant::now();
        tokio::select! {
            biased;
            done = &mut joining => {
                done?;
                return Ok(trips);
            }
            pong = other.ping_in_play(0) => {
                anyhow::ensure!(pong?.is_some(), "no pong");
                trips.push(sent.elapsed());
            }
        }
        tokio::time::sleep(Duration::from_millis(1)).await;
    }
}

fn main() -> anyhow::Result<()> {
    let server = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .enable_all()
        .build()?;
    let clients = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let mut trips = Vec::new();
    for _ in 0..JOINS {
        let instance = server.block_on(Instance::start(&config()?))?;
        trips.extend(clients.block_on(a_join(&instance))?);
        server.block_on(instance.shutdown());
    }
    trips.sort();
    let ms = |d: Duration| d.as_secs_f64() * 1e3;
    let at = |percent: usize| ms(trips[trips.len() * percent / 100]);
    writeln!(
        std::io::stdout(),
        "{} pings over {JOINS} joins: median {:.2} ms, p99 {:.2} ms, max {:.2} ms",
        trips.len(),
        at(50),
        at(99),
        ms(trips[trips.len() - 1]),
    )?;
    Ok(())
}
