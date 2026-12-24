//! Errors of the benchmark tool.

/// Why a benchmark step failed.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum BenchError {
    /// A scenario or behaviour file is wrong.
    #[error("{0}")]
    Format(String),
    /// A count expression is wrong.
    #[error("bad expression {0}")]
    Expr(String),
    /// A file could not be read or written.
    #[error("{0}")]
    Io(#[from] std::io::Error),
    /// The swarm cannot run at this size on this machine.
    #[error("{0}")]
    Limit(String),
    /// The instance could not be started or stopped.
    #[error("{0}")]
    Instance(String),
}
