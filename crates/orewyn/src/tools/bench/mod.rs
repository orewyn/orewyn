//! The benchmark tool: scenarios, simulated players, growth curves and the
//! regression gate. It drives an instance as a black box over the protocol
//! and knows Java packets only through `orewyn-testclient`.
#![forbid(unsafe_code)]
#![deny(missing_docs)]
#![allow(
    clippy::cast_precision_loss,
    reason = "metrics are approximate numbers: a count past 2^52 is not a benchmark"
)]
#![allow(
    clippy::print_stderr,
    reason = "a command line tool shows its progress"
)]
#![cfg_attr(test, allow(clippy::unwrap_used, reason = "tests fail loudly"))]

pub mod analysis;
pub mod baseline;
pub mod behaviour;
pub mod builtin;
pub mod compare;
pub mod curve;
pub mod curves_file;
pub mod error;
pub mod expr;
pub mod gate;
pub mod gate_run;
pub mod library;
pub mod metric;
pub mod reaction;
pub mod report;
pub mod rng;
pub mod runner;
pub mod scenario;
pub mod schedule;
pub mod speedup;
pub mod suite;
pub mod swarm;

pub use behaviour::{Behaviour, Step};
pub use error::BenchError;
pub use expr::Expr;
pub use scenario::Scenario;
pub use schedule::{Action, Plan, Schedule};
pub use swarm::{Observed, Swarm};
