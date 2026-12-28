//! An instance names the fix when its vanilla data is older than its code.

use crate::common::clock::count_ticks;
use orewyn::config::Config;
use orewyn::instance::Instance;

#[tokio::test]
async fn an_instance_refuses_data_of_another_extraction() {
    let data = tempfile::tempdir().expect("a temporary folder");
    let version = data.path().join(orewyn::version::VERSION_NAME);
    std::fs::create_dir(&version).expect("the version folder");
    std::fs::write(version.join("version.json"), "{}").expect("write");
    let toml = format!(
        "bind = \"127.0.0.1\"\nport = 0\ndata-dir = {:?}\n",
        data.path()
    );
    let config = Config::from_toml(&toml).expect("test config is valid");
    let Err(error) = Instance::start(&config).await.inspect(count_ticks) else {
        panic!("the instance started on stale data");
    };
    let error = format!("{error:#}");
    assert!(error.contains("cargo xtask extract-data"), "{error}");
}
