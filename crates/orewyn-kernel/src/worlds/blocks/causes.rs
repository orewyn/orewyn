//! `host:blocks/write`: what a plugin causes in a world, as vanilla's own causes would
//! ([ADR-0369](../../../../../docs/adr/ADR-0369-plugins-cause-what-vanilla-causes.md)).

use orewyn_contracts::contracts::Handle;
use orewyn_shared::world::behaviour::Growing;

use crate::kernel::Deed;
use crate::kernel::worlds::share::Limit;
use crate::kernel::worlds::{Op, Sender, Worlds, lock_err};

/// The most explosions that one plugin causes in one tick; the kernel runs 128 in a tick.
const MAX_EXPLOSIONS: usize = 16;

/// The most of the other causes of one plugin in one tick.
const MAX_OTHER: usize = 256;

/// The strongest explosion, in hundredths: four times TNT.
const MAX_POWER: u32 = 1600;

impl Worlds {
    /// A level event that the player `except` does not get ([`Deed::LevelEvent`]).
    ///
    /// # Errors
    ///
    /// A stale handle, and as for [`Self::cause`].
    pub fn level_event_except(
        &self,
        by: &Sender<'_>,
        world: Handle,
        (pos, event, data): ([i32; 3], i32, i32),
        except: Handle,
    ) -> Result<(), String> {
        let except = Some(self.player(except)?);
        let deed = Deed::LevelEvent {
            pos,
            event,
            data,
            except,
        };
        self.cause(by, world, deed)
    }

    /// Asks to cause `deed` in a world at the end of the tick.
    ///
    /// # Errors
    ///
    /// A handle that is no world, a point that is not finite, a power out of range, or more
    /// than a plugin may cause in one tick.
    pub fn cause(&self, by: &Sender<'_>, world: Handle, deed: Deed) -> Result<(), String> {
        let world = self.known(world)?;
        let finite = |at: [f64; 3]| {
            at.iter()
                .all(|v| v.is_finite())
                .then_some(())
                .ok_or_else(|| "a point is not finite".to_owned())
        };
        let explosion = match deed {
            Deed::Explode { at, power, .. } => {
                finite(at)?;
                if !(1..=MAX_POWER).contains(&power) {
                    return Err(format!("a power is 0.01 to {}", MAX_POWER / 100));
                }
                true
            }
            Deed::Lightning { at, .. } => {
                finite(at)?;
                false
            }
            // The host checks what it names before it asks.
            Deed::Break(_)
            | Deed::Grow { .. }
            | Deed::Visit { .. }
            | Deed::LevelEvent { .. }
            | Deed::Entity(_)
            | Deed::Schedule(..) => false,
        };
        let (limit, most) = if explosion {
            (Limit::Explosions, MAX_EXPLOSIONS)
        } else {
            (Limit::Causes, MAX_OTHER)
        };
        let mut q = self.queue.lock().map_err(|_| lock_err())?;
        let (waiting, _) = q.share.used(by.plugin, limit);
        if waiting >= most {
            let what = if explosion {
                "explosions"
            } else {
                "changes of this kind"
            };
            return Err(format!("a plugin causes at most {most} {what} in one tick"));
        }
        q.share.record(by.plugin, limit, 1, 0);
        Self::push_locked(&mut q, by, Op::Cause(world, deed));
        Ok(())
    }

    /// Asks for bone meal or a whole tree at `pos` at the end of the tick, and returns the
    /// number of the request. The answer says whether the block took it.
    ///
    /// # Errors
    ///
    /// As [`Worlds::cause`].
    pub fn grow(
        &self,
        by: &Sender<'_>,
        world: Handle,
        pos: [i32; 3],
        how: Growing,
    ) -> Result<u64, String> {
        let ticket = self.reply_ticket(by)?;
        let deed = Deed::Grow {
            pos,
            how,
            plugin: by.plugin.to_owned(),
            ticket,
        };
        self.cause(by, world, deed).map(|()| ticket)
    }
}
