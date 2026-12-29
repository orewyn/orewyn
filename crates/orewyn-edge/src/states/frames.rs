//! Packets framed once, for every client that gets the same bytes
//! ([ADR-2940](../../../../docs/adr/ADR-2940-a-change-is-encoded-once.md)).

use crate::protocol::{Encode, Packet, marker};

use crate::edge::context::EdgeContext;

/// Play packets framed one after another, with the compression of the instance.
pub(super) struct Frames<'a> {
    ctx: &'a EdgeContext,
    pub bytes: Vec<u8>,
}

impl<'a> Frames<'a> {
    pub(super) const fn new(ctx: &'a EdgeContext) -> Self {
        Self {
            ctx,
            bytes: Vec::new(),
        }
    }

    pub(super) fn push<P>(&mut self, packet: &P)
    where
        P: Packet<StateMarker = marker::Play, DirectionMarker = marker::Clientbound> + Encode,
    {
        let payload = crate::edge::io::payload(packet);
        let threshold = self.ctx.settings.compression;
        let threshold = threshold.map(|t| usize::try_from(t).unwrap_or(usize::MAX));
        self.bytes
            .extend(crate::net::frame::encode(&payload, threshold));
    }
}
