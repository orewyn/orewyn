//! What a plugin records with the logger, the meter and the tracer of the SDK
//! (`host:telemetry`, ADR-0545).

use std::time::Duration;

use orewyn::clock::{Clock as _, SystemClock};

use super::collector::Collector;
use super::traces::{hex, traced};
use super::{get, sample};
use crate::common::plugins::{package_of, start};
use crate::common::replays::traffic;

#[tokio::test]
async fn the_endpoint_serves_the_metrics_of_a_plugin() {
    let dir = package_of("orewyn_test_telemetry");
    let instance = start(&dir, "[metrics]\nenabled = true\nport = 0\n").await;
    let addr = instance.metrics_addr().expect("metrics are on");
    traffic(instance.local_addr()).await;
    instance.command("round solo");
    let started = SystemClock.now();
    // The job is the last to record.
    let answer = loop {
        let answer = get(addr, "/metrics").await;
        if answer.contains("test_telemetry_jobs") {
            break answer;
        }
        assert!(
            SystemClock.since(started) < Duration::from_secs(20),
            "{answer}"
        );
        tokio::time::sleep(Duration::from_millis(50)).await;
    };
    let of = "plugin_id=\"test:telemetry\"";
    for (series, value) in [
        (
            format!("test_telemetry_rounds_total{{{of},test_telemetry_mode=\"solo\"}}"),
            1.0,
        ),
        (format!("test_telemetry_waiting{{{of}}}"), 4.0),
        (
            format!("test_telemetry_round_duration_seconds_sum{{{of}}}"),
            0.2,
        ),
        (format!("test_telemetry_jobs_total{{{of}}}"), 1.0),
    ] {
        assert!((sample(&answer, &series) - value).abs() < 1e-9, "{answer}");
    }
    let pings = sample(&answer, &format!("test_telemetry_pings_total{{{of}}}"));
    assert!(pings >= 1.0, "a decide handler records too");
    assert!(!answer.contains("Bad"), "{answer}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_collector_gets_the_spans_metrics_and_lines_of_a_plugin() {
    let (collector, addr) = Collector::start("http").await;
    let dir = package_of("orewyn_test_telemetry");
    let otlp = "traces = true\nlogs = true\nmetrics = true\nslow-tick-ms = 0\n";
    let printed = traced(&dir, addr, otlp, "round solo\n").await;
    let got = collector.0.lock().unwrap();

    let span = |name: &str| {
        let found = got.spans.iter().find(|s| s.name == name);
        found.unwrap_or_else(|| panic!("no {name} in {:?}", got.spans))
    };
    let round = span("test.telemetry.round.start");
    let has = |name: &str, value: &str| {
        let of = round.attributes.iter().find(|a| a.key == name);
        assert!(format!("{of:?}").contains(value), "{name}: {of:?}");
    };
    has("plugin.id", "test:telemetry");
    has("minecraft.world.id", "orewyn:world");
    has("test.telemetry.mode", "solo");
    let call = got.spans.iter().find(|s| s.span_id == round.parent_span_id);
    assert_eq!(call.unwrap().name, "plugin.call");
    let map = span("test.telemetry.map.load");
    assert_eq!(map.parent_span_id, round.span_id);
    assert_eq!(map.status.as_ref().unwrap().code, 2, "an error");
    span("test.telemetry.forgotten");

    assert!(got.metrics.iter().any(|m| m == "test.telemetry.rounds"));

    let line = printed.lines().find(|l| l.contains("a round starts"));
    let line = line.unwrap();
    for part in [
        "plugin.id=test:telemetry test.telemetry.mode=solo test.telemetry.size=3",
        &format!("span_id={}", hex(&round.span_id)),
    ] {
        assert!(line.contains(part), "{line}");
    }
    assert_eq!(
        printed
            .matches("telemetry of the plugin is left out")
            .count(),
        1
    );
    let exported = format!("{:?}", got.logs);
    assert!(exported.contains("test.telemetry.size"), "{exported}");
}
