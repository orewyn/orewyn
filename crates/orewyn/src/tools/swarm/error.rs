//! Errors of the swarm.

/// Why a swarm could not run.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum SwarmError {
    /// A behaviour is wrong or unknown.
    #[error("{0}")]
    Format(String),
    /// The swarm cannot run this many players on this machine.
    #[error("{0}")]
    Limit(String),
}
