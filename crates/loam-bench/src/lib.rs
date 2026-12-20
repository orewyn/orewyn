//! The benchmark tool: scenarios, simulated players, growth curves and the
//! regression gate. It drives an instance as a black box over the protocol
//! and knows Java packets only through `loam-testclient`.
#![forbid(unsafe_code)]
#![deny(missing_docs)]
#![cfg_attr(test, allow(clippy::unwrap_used, reason = "tests fail loudly"))]

pub mod behaviour;
pub mod builtin;
pub mod error;
pub mod expr;
pub mod rng;
pub mod scenario;
pub mod schedule;
pub mod swarm;

pub use behaviour::{Behaviour, Step};
pub use error::BenchError;
pub use expr::Expr;
pub use scenario::Scenario;
pub use schedule::{Action, Plan, Schedule};
pub use swarm::{Observed, Swarm};
