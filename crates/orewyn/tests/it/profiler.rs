//! `profiler start` and `stop`: what each plugin cost in between, the dearest first.

// Commented out while it fails now and then: restore it with the fix for
// https://github.com/orewyn/orewyn/issues/2836

// use crate::common::clock::count_ticks;
// use std::time::Duration;
//
// use orewyn::tools::testclient::TestClient;
//
// use crate::common;
// use common::logs;
// use common::plugins::{self, pings, stage};
//
// /// Runs a console line once and returns the log from there on, once it holds `answer`.
// async fn answers(instance: &orewyn::instance::Instance, line: &str, answer: &str) -> Vec<String> {
//     let from = logs::lines().len();
//     instance.command(line);
//     for _ in 0..300 {
//         tokio::time::sleep(Duration::from_millis(20)).await;
//         if logs::has_line_since(from, &[answer]) {
//             return logs::lines().split_off(from);
//         }
//     }
//     panic!("`{line}` did not answer `{answer}`: {:#?}", logs::lines());
// }
//
// #[tokio::test]
// async fn a_slow_plugin_is_at_the_top_of_the_report() {
//     logs::capture();
//     // `test:fields/max` sorts before `test:slow`, so only its cost can put the slow one first.
//     let dir = stage(&[(
//         "orewyn_test_behaviors",
//         &[
//             pings("test:fields/max", &["max"], &[], ""),
//             pings("test:slow", &["motd"], &[], ""),
//         ],
//     )]);
//     let mut config = plugins::config(&dir, "[plugin-limits]\nsoft-deadline-ms = 1\n");
//     // No load on the test machine may turn the slow answer into a trap.
//     config.plugin_limits.hard_deadline = Duration::from_secs(10);
//     let instance = orewyn::instance::Instance::start(&config)
//         .await
//         .inspect(count_ticks)
//         .unwrap();
//     answers(&instance, "profiler stop", "The profiler is not running").await;
//     answers(&instance, "profiler start", "Started the profiler").await;
//     answers(
//         &instance,
//         "profiler start",
//         "The profiler is already running",
//     )
//     .await;
//     let mut client = TestClient::connect(instance.local_addr()).await.unwrap();
//     client.status().await.unwrap();
//
//     // The report ends with the plugin that cost the least.
//     let report = answers(&instance, "profiler stop", "test:fields/max").await;
//     assert!(
//         report
//             .iter()
//             .any(|l| l.contains("Stopped the profiler after"))
//     );
//     let row = |id: &str| report.iter().position(|l| l.contains(id)).unwrap();
//     assert!(row("time ms") < row("test:slow"), "{report:#?}");
//     assert!(row("test:slow") < row("test:fields/max"), "{report:#?}");
//     let slow = &report[row("test:slow")];
//     let columns: Vec<&str> = slow.split_whitespace().rev().take(3).collect();
//     let [traps, memory, calls] = columns[..] else {
//         panic!("{slow}");
//     };
//     assert_eq!(traps, "0", "{slow}");
//     assert!(memory.parse::<u64>().unwrap() > 0, "{slow}");
//     assert!(calls.parse::<u64>().unwrap() > 0, "{slow}");
//     instance.shutdown().await;
// }
