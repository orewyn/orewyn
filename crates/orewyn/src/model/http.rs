//! An HTTP request on its way from the listener to a plugin, and the way back.

use std::sync::mpsc::TrySendError;

use orewyn_shared::world::http::{Request, Response};
use tokio::sync::oneshot;

use crate::model::link::{EdgeEvent, EdgeLink};

/// Where the response to one request goes.
#[derive(Debug)]
pub struct HttpAnswer(oneshot::Sender<Response>);

impl HttpAnswer {
    /// Sends the response. The client may have gone, which is no error.
    pub fn send(self, response: Response) {
        let _ = self.0.send(response);
    }

    /// Whether nobody waits for the response any more.
    #[must_use]
    pub fn is_closed(&self) -> bool {
        self.0.is_closed()
    }
}

/// A request whose path still starts with `/<namespace>/<name>`.
#[derive(Debug)]
pub struct HttpCall {
    /// The request.
    pub request: Request,
    /// Where its response goes.
    pub answer: HttpAnswer,
}

impl EdgeLink {
    /// Gives the kernel an HTTP request and returns where the response
    /// arrives; `None` when the queue is full.
    #[must_use]
    pub fn http(&self, request: Request) -> Option<oneshot::Receiver<Response>> {
        let (answer, response) = oneshot::channel();
        let call = HttpCall {
            request,
            answer: HttpAnswer(answer),
        };
        match self.queue_event(EdgeEvent::Http(Box::new(call))) {
            Err(refused) if matches!(*refused, TrySendError::Full(_)) => None,
            _ => Some(response),
        }
    }
}
