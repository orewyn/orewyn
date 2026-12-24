//! The wait for a player to accept the code of conduct.

use std::time::{Duration, Instant};

use crate::model::ClientInfo;
use crate::protocol::generated::configuration::Serverbound;
use crate::protocol::generated::configuration::clientbound::{CodeOfConduct, KeepAlive};
use crate::protocol::marker;
use tokio::time::{interval_at, sleep};

use crate::edge::context::EdgeContext;
use crate::edge::error::EdgeError;
use crate::edge::io::Io;
use crate::edge::rate::PacketBudget;
use crate::edge::states::configuration;

/// Shows the code of conduct, if there is one, and waits until the player
/// accepts it. Keep-alives hold the connection open while they read.
pub(crate) async fn wait(
    io: &mut Io<marker::Configuration>,
    ctx: &EdgeContext,
    info: &mut ClientInfo,
) -> Result<(), EdgeError> {
    let s = &ctx.settings;
    let Some(conduct) = &s.code_of_conduct else {
        return Ok(());
    };
    let Some(text) = conduct.text(&info.locale) else {
        return Ok(());
    };
    io.send(&CodeOfConduct { text: text.clone() }).await?;
    let start = Instant::now();
    let mut rate = PacketBudget::new(s.max_packets_per_second, start);
    let period = s.keep_alive_interval;
    let mut ticker = interval_at(tokio::time::Instant::now() + period, period);
    let mut pending: Option<(i64, Instant)> = None;
    let deadline = sleep(conduct.timeout);
    tokio::pin!(deadline);
    loop {
        tokio::select! {
            () = &mut deadline => {
                return Err(timed_out(io, "the code of conduct to be accepted", conduct.timeout).await);
            }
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
                match &packet {
                    Serverbound::AcceptCodeOfConduct(_) => return Ok(()),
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
