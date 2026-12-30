//! The status pings and logins that wait for the kernel's answer.

use std::sync::atomic::Ordering;
use std::sync::mpsc::TrySendError;
use std::time::Duration;

use tokio::sync::oneshot;
use uuid::Uuid;

use super::{EdgeEvent, EdgeLink, LoginEvent, StatusEvent};
use crate::model::login::{LoginDecision, LoginRequest};
use crate::model::status::{StatusDecision, StatusRequest};
use crate::model::text::Text;
use crate::model::{SwitchRequest, Transition};
use crate::telemetry::context;

/// How much longer than a status ping a login waits for its answer. A login
/// that gets no answer is refused, so a slow tick must not be enough.
const LOGIN_SLACK: Duration = Duration::from_secs(2);

/// The least time a login waits for the kernel.
const LOGIN_WAIT: Duration = Duration::from_secs(5);

impl EdgeLink {
    /// Raises the status event and waits for the decisions. Returns no
    /// decisions when the queue is full, the kernel is gone or the wait is over.
    pub async fn status(&self, request: StatusRequest) -> StatusDecision {
        let (reply, answer) = oneshot::channel();
        match self.status.try_send(StatusEvent { request, reply }) {
            Ok(()) => {}
            Err(TrySendError::Full(_)) => {
                if self.acts.status_full.tell() {
                    tracing::warn!("the status queue is full; answering with the defaults");
                }
                return StatusDecision::default();
            }
            Err(TrySendError::Disconnected(_)) => return StatusDecision::default(),
        }
        self.bell.notify_one();
        match tokio::time::timeout(self.status_wait, answer).await {
            Ok(Ok(decision)) => decision,
            Ok(Err(_)) | Err(_) => StatusDecision::default(),
        }
    }

    /// Raises the login event and waits for the answer. A full queue, a
    /// kernel that is gone or a wait that ends refuses the login: a login
    /// that no plugin could check does not go through.
    pub async fn login(&self, request: LoginRequest) -> LoginDecision {
        let busy = || LoginDecision::Refuse(Text::plain("The server is busy. Try again."));
        let (reply, mut answer) = oneshot::channel();
        let trace = context::of(&tracing::Span::current());
        match self.login.try_send(LoginEvent {
            request,
            trace,
            reply,
        }) {
            // Counted after it is queued, as a join is.
            Ok(()) => {
                self.logins.fetch_add(1, Ordering::SeqCst);
            }
            Err(TrySendError::Full(_)) => {
                if self.acts.login_full.tell() {
                    tracing::warn!("the login queue is full; refusing a login");
                }
                return busy();
            }
            Err(TrySendError::Disconnected(_)) => return busy(),
        }
        self.bell.notify_one();
        // A login waits longer than a status ping: it fails closed, so a tick that is late must
        // not refuse the player.
        let wait = self.status_wait.saturating_add(LOGIN_SLACK).max(LOGIN_WAIT);
        match tokio::time::timeout(wait, &mut answer).await {
            Ok(Ok(decision)) => decision,
            Ok(Err(_)) => busy(),
            // After `close` the kernel cannot send, so it gives up the place. An answer
            // that came first holds a place, so it must not be lost.
            Err(_) => {
                answer.close();
                answer.try_recv().unwrap_or_else(|_| busy())
            }
        }
    }

    /// Raises the switch event and waits for what the client is to see. A full queue, a kernel that is gone or a
    /// wait that ends keeps the screen.
    pub async fn switching(&self, request: SwitchRequest) -> Transition {
        let (answer, reply) = oneshot::channel();
        if !self.presence_event(EdgeEvent::Switching { request, answer }) {
            return Transition::Screen;
        }
        self.bell.notify_one();
        let wait = self.status_wait.saturating_add(LOGIN_SLACK).max(LOGIN_WAIT);
        match tokio::time::timeout(wait, reply).await {
            Ok(Ok(transition)) => transition,
            _ => Transition::Screen,
        }
    }

    /// How many logins the edge has queued for the kernel, whether or not it has answered.
    #[cfg(feature = "harness")]
    #[must_use]
    pub fn logins_queued(&self) -> u64 {
        self.logins.load(Ordering::SeqCst)
    }

    /// Tells the kernel that an accepted login ended before play.
    pub fn login_abandoned(&self, uuid: Uuid) {
        self.presence_event(EdgeEvent::LoginAbandoned { uuid });
    }
}
