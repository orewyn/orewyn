//! The scenario: the inputs of a run, and nothing else.

use std::path::PathBuf;

/// What a scripted player does.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    /// The player stands at a position (a movement packet).
    MoveTo(f64, f64, f64),
    /// The player reads the block at a position from the chunks the instance sent, and the log
    /// gets a `block` observation, `x,y,z name[properties]`, or `unloaded` when the player
    /// never received that chunk. Use [`Scenario::observe_block`](crate::Scenario::observe_block).
    ObserveBlock(i32, i32, i32),
}

/// A scripted step: an action of one player, or a look at the server list.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Scripted {
    Act(String, Action),
    Status,
}

/// The inputs of a run. A run is deterministic: the same scenario gives the
/// same observation log.
#[derive(Debug, Clone)]
pub struct Plan {
    pub(crate) seed: u64,
    pub(crate) packages: Vec<PathBuf>,
    pub(crate) under_test: bool,
    /// A package under test by path, instead of `LOAM_PACKAGE`.
    pub(crate) tested: Option<PathBuf>,
    pub(crate) worlds: Vec<String>,
    pub(crate) generator: Option<String>,
    pub(crate) players: Vec<String>,
    pub(crate) steps: u64,
    pub(crate) script: Vec<(u64, Scripted)>,
    pub(crate) reload_at: Option<u64>,
    pub(crate) name: String,
}

impl Plan {
    pub(crate) fn new(name: &str) -> Self {
        Self {
            seed: 0,
            packages: Vec::new(),
            under_test: false,
            tested: None,
            worlds: Vec::new(),
            generator: None,
            players: Vec::new(),
            steps: 10,
            script: Vec::new(),
            reload_at: None,
            name: name.to_owned(),
        }
    }
}

/// The world names of a plan as IDs (`arena-1` is `loam:arena-1`).
pub(crate) fn world_ids(worlds: &[String]) -> Vec<String> {
    if worlds.is_empty() {
        return vec!["loam:world".to_owned()];
    }
    worlds
        .iter()
        .map(|w| {
            if w.contains(':') {
                w.clone()
            } else {
                format!("loam:{w}")
            }
        })
        .collect()
}
