//! What one tick sends a client leaves in one write
//! ([ADR-0325](../../../../../docs/adr/ADR-0325-a-tick-s-packets-leave-in-one-write.md)).

use tokio::sync::{mpsc, watch};

use crate::model::{COMMAND_QUEUE, ConnectionInfo, PlayerCommand, Travel};
use crate::net::auth::session::Profile;
use crate::protocol::marker;

use crate::edge::context::EdgeContext;
use crate::edge::error::EdgeError;
use crate::edge::io::Io;
use crate::edge::states::control::Control;
use crate::edge::states::switch::Moves;

/// Says when the packets that commands queued are written.
pub(super) struct Batch {
    ticks: watch::Receiver<u64>,
    /// The tick that ran when packets were last left to wait for its end.
    waiting: Option<u64>,
}

impl Batch {
    pub(super) fn new(ctx: &EdgeContext) -> Self {
        Self {
            ticks: ctx.link.ticks(),
            waiting: None,
        }
    }

    pub(super) const fn waits(&self) -> bool {
        self.waiting.is_some()
    }

    /// Returns when the tick that the packets wait for is over.
    pub(super) async fn tick_over(&mut self) {
        if let Some(tick) = self.waiting {
            // A kernel that is gone ends no tick: then nothing waits.
            let _ = self.ticks.wait_for(|now| *now != tick).await;
        }
        self.waiting = None;
    }

    /// Writes what was queued while the client was held back, unless a tick runs that may
    /// send it more. Packets of a tick before this one do not wait again.
    pub(super) async fn written(&mut self, io: &mut Io<marker::Play>) -> Result<(), EdgeError> {
        io.release();
        let now = *self.ticks.borrow();
        let late = self.waiting.is_some_and(|tick| tick != now);
        if now % 2 == 1 && !late {
            self.waiting = Some(now);
            return Ok(());
        }
        self.waiting = None;
        io.flush().await
    }

    /// Runs `first` and every command that waits behind it, and writes their packets at once.
    /// Without a `first` the kernel has dropped the player.
    pub(super) async fn commands(
        &mut self,
        io: &mut Io<marker::Play>,
        ctx: &EdgeContext,
        (control, moves): (&mut Control, &mut Moves),
        (profile, connection): (&Profile, &ConnectionInfo),
        (first, queue): (Option<PlayerCommand>, &mut mpsc::Receiver<PlayerCommand>),
    ) -> Result<(), EdgeError> {
        let Some(mut command) = first else {
            // On a proxy, a player whose game instance is lost moves to another one.
            return moves.dropped(io, ctx).await;
        };
        io.hold();
        // Bounded, so that the other work of the connection gets its turn.
        let mut left = COMMAND_QUEUE;
        loop {
            match command {
                PlayerCommand::Travel(Travel::Switch { instance }) => {
                    moves.ask(io, ctx, &instance, (profile, connection)).await?;
                }
                c => control.run(io, ctx, profile.id, c).await?,
            }
            left -= 1;
            if left == 0 || moves.lost() {
                break;
            }
            // A closed queue is seen by the next receive.
            let Ok(next) = queue.try_recv() else { break };
            command = next;
        }
        self.written(io).await
    }
}
