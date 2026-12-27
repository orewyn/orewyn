//! The error of SDK calls.

use alloc::string::String;
use core::fmt;

use orewyn_shared::world::cluster::ClusterError;

/// A call to the host or to a contract failed. Every call returns `Result`:
/// a provider can be disabled, a handle can be stale, and a grant can be missing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    message: String,
    cluster: Option<ClusterError>,
}

impl Error {
    /// An error with a message.
    #[must_use]
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            cluster: None,
        }
    }

    /// What went wrong, in the host's words.
    #[must_use]
    pub fn message(&self) -> &str {
        &self.message
    }

    /// Why a cluster call failed ([`crate::cluster`]). It is `None` for every other error.
    #[must_use]
    pub fn cluster(&self) -> Option<&ClusterError> {
        self.cluster.as_ref()
    }
}

impl From<ClusterError> for Error {
    fn from(why: ClusterError) -> Self {
        Self {
            message: alloc::format!("{why}"),
            cluster: Some(why),
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl From<String> for Error {
    fn from(message: String) -> Self {
        Self::new(message)
    }
}
