//! A claim that a game instance asked for, in the trace of the login that it
//! is for.

use tracing::Instrument as _;
use tracing::field::Empty;

use super::messages::FromService;
use super::{Claim, Held};
use crate::telemetry::{context, spans};

/// Claims `key` for `game` and answers the claim `id`. With `join`, whoever holds it is told to give it up.
pub(super) async fn claim(
    held: &Held,
    game: &str,
    id: u64,
    key: String,
    join: bool,
    trace: Option<&str>,
) -> anyhow::Result<FromService> {
    let span = tracing::info_span!(
        parent: None,
        "cluster.claim",
        otel.kind = "server",
        service.peer.name = game,
        error.type = Empty,
        otel.status_code = Empty,
    );
    context::follow(&span, trace);
    let gone = |holder: &str| held.gone(holder);
    let claim = held
        .storage
        .claim(&key, game, &gone)
        .instrument(span.clone())
        .await;
    spans::failed(&span, claim.is_err().then_some("storage"));
    let claim = claim?;
    if join && let Claim::Held { by } = &claim {
        // A holder that is not linked is taken over in time instead.
        let _ = held.wanted.send((by.clone(), key));
    }
    Ok(FromService::Claimed { id, claim })
}
