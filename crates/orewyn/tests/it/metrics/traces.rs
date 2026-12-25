//! Pushing the traces and the log to a collector. Both belong to the process,
//! so these tests run the binary.

use std::collections::BTreeSet;

use opentelemetry_proto::tonic::common::v1::any_value::Value;
use opentelemetry_proto::tonic::logs::v1::LogRecord;
use opentelemetry_proto::tonic::trace::v1::Span;

use super::collector::Collector;
use crate::common::plugins::{Dir, config_text, stage};
use crate::log_files::run;

/// Runs the binary with these lines of `[otlp]`, and returns what it printed.
pub(super) async fn traced(
    plugins: &Dir,
    collector: std::net::SocketAddr,
    otlp: &str,
    typed: &str,
) -> String {
    let dir = tempfile::tempdir().unwrap();
    let toml = format!(
        "{}\n[otlp]\nendpoint = \"http://{collector}\"\n{otlp}",
        config_text(plugins, "[plugin-limits]\nhard-deadline-ms = 24\n")
    );
    run(dir.path(), &toml, typed).await
}

fn names(spans: &[Span]) -> BTreeSet<&str> {
    spans.iter().map(|s| s.name.as_str()).collect()
}

/// An ID as the log prints it.
pub(super) fn hex(id: &[u8]) -> String {
    use std::fmt::Write as _;
    let mut text = String::new();
    for b in id {
        write!(text, "{b:02x}").unwrap();
    }
    text
}

fn text(log: &LogRecord) -> &str {
    match log.body.as_ref().and_then(|b| b.value.as_ref()) {
        Some(Value::StringValue(s)) => s,
        _ => "",
    }
}

#[tokio::test]
async fn a_run_is_traced_over_http_and_grpc() {
    for protocol in ["http", "grpc"] {
        let (collector, addr) = Collector::start(protocol).await;
        let otlp = format!("traces = true\nslow-tick-ms = 0\nprotocol = \"{protocol}\"\n");
        let printed = traced(&stage(&[]), addr, &otlp, "save-all\n").await;
        let got = collector.0.lock().unwrap();
        let names = names(&got.spans);
        for name in [
            "minecraft.command.execute",
            "minecraft.save",
            "minecraft.server.start",
            "minecraft.server.stop",
            "minecraft.tick",
            "minecraft.tick.worlds",
        ] {
            assert!(names.contains(name), "{protocol}: no {name} in {names:?}");
        }
        for s in &got.spans {
            let tick = s.name.starts_with("minecraft.tick.");
            assert_eq!(tick, !s.parent_span_id.is_empty(), "{}", s.name);
        }
        // The log says to which trace a line belongs.
        let stop = got.spans.iter().find(|s| s.name == "minecraft.server.stop");
        let id = hex(&stop.unwrap().trace_id);
        let down = printed.lines().find(|l| l.contains("shutting down"));
        let down = down.unwrap();
        assert!(down.contains(&format!("trace_id={id} span_id=")), "{down}");
    }
}

#[tokio::test]
async fn only_slow_ticks_are_traced() {
    let (collector, addr) = Collector::start("http").await;
    traced(
        &stage(&[]),
        addr,
        "traces = true\nslow-tick-ms = 60000\n",
        "",
    )
    .await;
    let got = collector.0.lock().unwrap();
    let names = names(&got.spans);
    assert!(names.contains("minecraft.server.stop"), "{names:?}");
    assert!(!names.iter().any(|n| n.starts_with("minecraft.tick")));
}

#[tokio::test]
async fn the_log_is_pushed_without_secrets_and_addresses() {
    let (collector, addr) = Collector::start("http").await;
    let printed = traced(&stage(&[]), addr, "logs = true\n", "ban-ip 203.0.113.7\n").await;
    assert!(
        printed.contains("msg=\"shutting down\""),
        "the console goes on"
    );
    assert!(!printed.contains("trace_id="), "no traces unasked");
    let got = collector.0.lock().unwrap();
    assert!(got.spans.is_empty());
    let down = got.logs.iter().find(|l| text(l) == "shutting down");
    assert_eq!(down.unwrap().severity_text, "INFO");
    let all = format!("{:?}", got.logs);
    assert!(!all.contains("203.0.113.7"), "{all}");
}
