//! Region scope: calls between scopes, in the documented order.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use crate::common;

use common::plugins::{self, manifest, region, stage};
use common::regions::{REGION_SCOPE, fly_to, texts, with_workers};
use common::worlds::{join, seen};

fn caller() -> String {
    region(
        "caller",
        &["region"],
        "[requires]\n\"test:greeter/api\" = \"^1\"\n",
    )
}

fn provider() -> String {
    manifest(
        "test:wasm-greeter",
        "[permissions]\nrequest = [\"host:log/write\"]\n[provides]\n\"test:greeter/api\" = \"1.0.0\"\n",
    )
    .replace("kind = \"extension\"", "kind = \"foundation\"")
}

/// Ann joins, then Bob joins and moves far away: three arrivals, in two regions.
async fn run(config: &str) -> (Vec<String>, Vec<String>) {
    let dir = stage(&[
        ("orewyn_test_region_caller", &[caller()]),
        ("orewyn_test_greeter_provider", &[provider()]),
    ])
    .set("test:region-caller", REGION_SCOPE);
    let instance = plugins::start(&dir, config).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    let a = texts(&seen(&mut ann, 500).await);
    let (mut bob, _) = join(&instance, "Bob").await;
    let mut b = texts(&seen(&mut bob, 500).await);
    fly_to(&mut bob, 600.0).await;
    b.extend(texts(&seen(&mut bob, 500).await));
    instance.shutdown().await;
    (a, b)
}

#[tokio::test]
async fn a_region_copy_calls_an_instance_provider_and_the_calls_run_in_one_order() {
    let want_a = ["region 1 call 2".to_owned()];
    let want_b = ["region 1 call 4".to_owned(), "region 2 call 6".to_owned()];
    // The same answers on one worker and on eight.
    for workers in [1, 8] {
        let (a, b) = run(&with_workers(workers)).await;
        assert_eq!(a, want_a, "{workers} workers");
        assert_eq!(b, want_b, "{workers} workers");
    }
}

#[tokio::test]
async fn calls_over_the_round_limit_fail_with_an_error_the_plugin_sees() {
    let config = format!("{}max-call-rounds = 1\n", with_workers(1));
    let (a, _) = run(&config).await;
    assert!(
        a.iter()
            .any(|t| t.starts_with("region 1 error") && t.contains("call-rounds")),
        "{a:?}"
    );
}
