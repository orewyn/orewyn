//! The HTTP requests that wait for the response of a plugin.

use crate::model::HttpAnswer;
use orewyn_shared::world::http::Response;

use super::{Worlds, lock_err};

/// The most requests of one plugin that wait for a response.
const MAX_WAITING: usize = 32;

impl Worlds {
    /// Keeps the way back of a request and returns its number. A plugin with
    /// too many open requests gets none: the client is told 503.
    pub(crate) fn http_wait(&self, plugin: &str, answer: HttpAnswer) -> Option<u64> {
        let mut q = self.queue.lock().ok()?;
        q.http.retain(|_, (_, a)| !a.is_closed());
        if q.http.values().filter(|(p, _)| p == plugin).count() >= MAX_WAITING {
            answer.send(Response::new(503));
            return None;
        }
        q.http_last += 1;
        let number = q.http_last;
        q.http.insert(number, (plugin.to_owned(), answer));
        Some(number)
    }

    /// Sends the response of a plugin to one of its requests. A number that
    /// waits for nothing is ignored, so that a replay, where nobody waits,
    /// gives the plugin the same answer.
    ///
    /// # Errors
    ///
    /// A response that the instance does not send.
    pub fn http_respond(
        &self,
        plugin: &str,
        number: u64,
        response: Response,
    ) -> Result<(), String> {
        if let Some(why) = response.refusal() {
            return Err(why.to_owned());
        }
        let mut q = self.queue.lock().map_err(|_| lock_err())?;
        if q.http.get(&number).is_some_and(|(p, _)| p == plugin)
            && let Some((_, answer)) = q.http.remove(&number)
        {
            answer.send(response);
        }
        Ok(())
    }
}
