//! The longest frame a client may send in each state
//! ([ADR-0116](../../../../docs/adr/ADR-0116-security-standards-and-their-guard-rails.md)).
//! A frame's length is the client's claim, and the connection makes room
//! for it, so a state whose packets are short accepts only short frames.

/// Handshake, status and login: the longest packet that the edge reads
/// is a stored cookie of 5,120 bytes.
pub(crate) const BEFORE_CONFIGURATION: usize = 8 * 1024;
/// Configuration: the longest is a custom payload of 32,767 bytes.
pub(crate) const CONFIGURATION: usize = 64 * 1024;
/// Play: the limit of the protocol.
pub(crate) const PLAY: usize = crate::net::MAX_FRAME;
