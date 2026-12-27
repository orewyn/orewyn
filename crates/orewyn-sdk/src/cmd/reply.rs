//! What a command method can return.

use alloc::string::{String, ToString};
use core::fmt::Display;

use crate::text::Text;

/// What a command method can return: the message for the sender, if any. An
/// `Err` is shown in red.
pub trait IntoReply {
    /// The message.
    fn into_reply(self) -> Option<Text>;

    /// Whether it says that the command failed.
    fn failed(&self) -> bool {
        false
    }
}

impl IntoReply for () {
    fn into_reply(self) -> Option<Text> {
        None
    }
}

impl IntoReply for Text {
    fn into_reply(self) -> Option<Text> {
        Some(self)
    }
}

impl IntoReply for String {
    fn into_reply(self) -> Option<Text> {
        Some(self.into())
    }
}

impl IntoReply for &str {
    fn into_reply(self) -> Option<Text> {
        Some(self.into())
    }
}

impl<T: IntoReply> IntoReply for Option<T> {
    fn into_reply(self) -> Option<Text> {
        self.and_then(IntoReply::into_reply)
    }

    fn failed(&self) -> bool {
        self.as_ref().is_some_and(IntoReply::failed)
    }
}

impl<T: IntoReply, E: Display> IntoReply for Result<T, E> {
    fn into_reply(self) -> Option<Text> {
        match self {
            Ok(ok) => ok.into_reply(),
            Err(e) => Some(Text::plain(e.to_string()).color("red")),
        }
    }

    fn failed(&self) -> bool {
        self.as_ref().map_or(true, IntoReply::failed)
    }
}
