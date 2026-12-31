//! What arrived from the client since the last wake of its connection: the budget, the
//! answers, and the counts ([ADR-0485](../../../../docs/adr/ADR-0485-connection-health.md)).

use std::time::Instant;

use crate::model::{ConnectionInfo, Meter};
use crate::net::auth::session::Profile;
use crate::protocol::generated::play::Serverbound;
use crate::protocol::marker;

use super::PACKETS_PER_WAKE;
use super::limits::{disconnect, within_budget};
use crate::edge::context::EdgeContext;
use crate::edge::error::EdgeError;
use crate::edge::io::Io;
use crate::edge::rate::PacketBudget;
use crate::edge::states::chat::ChatGate;
use crate::edge::states::control::Control;
use crate::edge::states::idle::Idle;
use crate::edge::states::switch::Moves;
use crate::edge::states::{budget, health, inbound};
use crate::protocol::Uuid;

/// What the connection keeps about what its client sends.
pub(super) struct Inbound {
    pub(super) gate: ChatGate,
    pub(super) rate: PacketBudget,
    pub(super) idle: Idle,
    /// The keep-alive that is not answered yet.
    pub(super) pending: Option<(i64, Instant)>,
    pub(super) meter: Meter,
    pub(super) burst: health::Burst,
}

impl Inbound {
    /// The state of a connection that enters play at `start`, with the
    /// keep-alive `pending` of the instance before.
    pub(super) fn new(
        ctx: &EdgeContext,
        player: Uuid,
        pending: Option<(i64, Instant)>,
        start: Instant,
    ) -> Self {
        let s = &ctx.settings;
        Self {
            gate: ChatGate::new(
                s.chat_spam_threshold_seconds,
                s.command_spam_threshold_seconds,
                start,
            ),
            rate: PacketBudget::new(s.max_packets_per_second, start),
            idle: Idle::new(start),
            pending,
            meter: ctx.link.meter(player),
            burst: health::Burst::default(),
        }
    }

    /// Handles `first` and what arrived with it, up to a limit that lets the other
    /// branches of the connection run.
    pub(super) async fn wake(
        &mut self,
        io: &mut Io<marker::Play>,
        ctx: &EdgeContext,
        (profile, connection): (&Profile, &mut ConnectionInfo),
        (control, moves): (&mut Control, &Moves),
        (first, heard): (Serverbound, Instant),
    ) -> Result<(), EdgeError> {
        let mut next = Some(first);
        let mut left = PACKETS_PER_WAKE;
        let mut read = self.burst.wake(heard);
        while let Some(packet) = next {
            within_budget(
                io,
                (&mut self.rate, &mut self.idle),
                &packet,
                (heard, ctx.clock.now()),
            )
            .await?;
            health::count(&mut read, &packet, io.read_bytes());
            if let Serverbound::CookieResponse(c) = &packet {
                moves.cookie(c);
            }
            let op = ctx.settings.access.level(profile.id) > 0;
            let gate = (&mut self.gate, op);
            // Nothing can answer for a game instance that is lost.
            let kick = if moves.lost() {
                None
            } else {
                let chat = (&mut *control, &connection.client);
                inbound::answer(io, ctx, profile, gate, chat, &packet).await?
            };
            if let Some(key) = kick {
                disconnect(io, key).await;
                return Err(EdgeError::Refused(key.to_owned()));
            }
            let held = (&mut self.pending, &self.meter);
            let client = &mut connection.client;
            if let Some(why) = inbound::incoming(ctx, profile, control, client, held, packet) {
                health::refused(&mut read, why);
            }
            left -= 1;
            next = if left == 0 {
                None
            } else {
                io.buffered(budget::decode)?
            };
        }
        if left == 0 {
            self.burst.cut(&read, ctx.clock.now());
        }
        read.budget_used = self.rate.used_percent();
        self.meter.read(&read);
        Ok(())
    }
}
