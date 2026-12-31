//! Stop, save and the idle timeout of the instance (`host:instance/operate`).

use alloc::string::String;

use crate::answer::Answer;
use crate::error::Error;

/// The name of the sender of the answer of a save among the host messages.
pub(crate) const SAVED_SENDER: &str = "host:instance/operate";

pub(crate) fn saved(ticket: u64, bytes: &[u8]) -> Answer<()> {
    let result = match bytes {
        [1] => Ok(()),
        _ => Err(Error::from(String::from("not everything was saved"))),
    };
    Answer::new(ticket, result)
}

#[cfg(orewyn_worlds)]
mod calls {
    use crate::answer::Ticket;
    use crate::ctx::Ctx;
    use crate::error::Error;
    use crate::world::host::instance::{operate, read};

    impl Ctx {
        /// Stops the instance, which saves as `/stop` does. Needs
        /// `host:instance/operate`, as each function below does up to
        /// [`Ctx::set_idle_timeout`], and applies at the end of the phase of
        /// the tick that runs.
        ///
        /// # Errors
        ///
        /// The host refuses the call.
        pub fn stop_instance(&mut self) -> Result<(), Error> {
            Ok(operate::stop()?)
        }

        /// Saves everything, as `/save-all`, also while the saving between
        /// ticks is off. It does not wait: whether everything was written
        /// arrives at `#[orewyn::saved]` with the ticket.
        ///
        /// # Errors
        ///
        /// The host refuses the call.
        pub fn save_instance(&mut self) -> Result<Ticket, Error> {
            Ok(Ticket(operate::save_all()?))
        }

        /// Turns the saving between ticks on or off, as `/save-on` and
        /// `/save-off`. With it off and after a save, the world files are at
        /// rest for a copy. A restart turns it on.
        ///
        /// # Errors
        ///
        /// The host refuses the call.
        pub fn set_autosave(&mut self, on: bool) -> Result<(), Error> {
            Ok(operate::set_autosave(on)?)
        }

        /// Sets the minutes after which an idle player is kicked, as
        /// `/setidletimeout`. 0 kicks none. A restart takes the config's.
        ///
        /// # Errors
        ///
        /// The instance is a game instance of a cluster, or the host refuses
        /// the call.
        pub fn set_idle_timeout(&mut self, minutes: u32) -> Result<(), Error> {
            Ok(operate::set_idle_timeout(minutes)?)
        }

        /// Whether the worlds are saved between ticks. Needs
        /// `host:instance/read`.
        ///
        /// # Errors
        ///
        /// The host refuses the call.
        pub fn autosave(&self) -> Result<bool, Error> {
            Ok(read::autosave()?)
        }
    }
}
