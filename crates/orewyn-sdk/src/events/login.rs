//! What a handler of `orewyn:player/login` may decide.

use alloc::string::String;

use super::decisions::decide_fn;
use super::player::{LOGIN_FIELDS, PlayerLogin};
use super::{Decisions, Value};
use crate::text::Text;

impl Decisions<PlayerLogin> {
    decide_fn!(
        /// Sets the text that a refused player reads.
        set_reason, LOGIN_FIELDS, "reason", into Set(impl Into<Text>) => Value::Text);
    decide_fn!(
        /// Sets the refusal text at override rank.
        override_reason, LOGIN_FIELDS, "reason", into Override(impl Into<Text>) => Value::Text);
    decide_fn!(
        /// On a proxy, sends the player to the game instance of this name in
        /// `cluster.games`. A login to a name that is not linked is refused. A
        /// game instance ignores it.
        set_instance, LOGIN_FIELDS, "instance", into Set(impl Into<String>) => Value::Str);
    decide_fn!(
        /// Names the game instance at override rank.
        override_instance, LOGIN_FIELDS, "instance", into Override(impl Into<String>) => Value::Str);
}
