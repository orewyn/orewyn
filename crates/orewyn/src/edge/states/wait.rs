//! A wait in configuration for something that the player does.

use std::time::{Duration, Instant};

use crate::model::ClientInfo;
use crate::protocol::generated::configuration::Serverbound;
use crate::protocol::generated::configuration::clientbound::KeepAlive;
use crate::protocol::marker;
use tokio::time::{interval_at, sleep};

use crate::edge::context::EdgeContext;
use crate::edge::error::EdgeError;
use crate::edge::io::Io;
use crate::edge::rate::PacketBudget;
use crate::edge::states::configuration;

/// Reads until `answer` finds what it waits for in a packet, at most for
/// `limit`. Keep-alives hold the connection open meanwhile.
pub(crate) async fn answer<T>(
    io: &mut Io<marker::Configuration>,
    ctx: &EdgeContext,
    info: &mut ClientInfo,
    limit: Duration,
    waiting_for: &'static str,
    answer: impl Fn(&Serverbound) -> Option<T>,
) -> Result<T, EdgeError> {
    let s = &ctx.settings;
    let start = Instant::now();
    let mut rate = PacketBudget::new(s.max_packets_per_second, start);
    let period = s.keep_alive_interval;
    let mut ticker = interval_at(tokio::time::Instant::now() + period, period);
    let mut pending: Option<(i64, Instant)> = None;
    let deadline = sleep(limit);
    tokio::pin!(deadline);
    loop {
        tokio::select! {
            () = &mut deadline => return Err(timed_out(io, waiting_for, limit).await),
            _ = ticker.tick() => match pending {
                Some((_, sent)) if sent.elapsed() >= s.keep_alive_timeout => {
                    return Err(timed_out(io, "a keep-alive", s.keep_alive_timeout).await);
                }
                Some(_) => {}
                None => {
                    let id = i64::try_from(start.elapsed().as_millis()).unwrap_or(i64::MAX);
                    io.send(&KeepAlive { id }).await?;
                    pending = Some((id, Instant::now()));
                }
            },
            packet = io.next(Serverbound::decode) => {
                let packet = packet?;
                if !rate.take(Instant::now()) {
                    configuration::disconnect(io, "Too many packets").await;
                    return Err(EdgeError::Flood { per_second: rate.per_second() });
                }
                if let Some(found) = answer(&packet) {
                    return Ok(found);
                }
                match &packet {
                    Serverbound::KeepAlive(k) if pending.is_some_and(|(id, _)| id == k.id) => {
                        pending = None;
                    }
                    other => configuration::note(info, other),
                }
            }
        }
    }
}

/// Tells the client that it took too long.
async fn timed_out(
    io: &mut Io<marker::Configuration>,
    waiting_for: &'static str,
    after: Duration,
) -> EdgeError {
    configuration::disconnect(io, "Timed out").await;
    EdgeError::Timeout { waiting_for, after }
}
