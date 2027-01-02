//! The version of the link messages, and the first version of each addition.

use crate::model::PlayerCommand;
use crate::net::link::Version;

/// The version of the messages of this release. 22 added [`PlayerCommand::PostEffects`], 23
/// [`ChatLine::command`](crate::model::ChatLine::command) and
/// [`PlayerCommand::DeleteChat`], 24 [`PlayerCommand::ProxyTree`], 25
/// [`PlayerCommand::TurnView`], 26 [`PlayerCommand::ChatWords`].
pub const VERSION: Version = Version(26);

/// The oldest version of the link messages that this release still speaks. It is
/// never above the [`VERSION`] of the last release, which `cargo xtask check`
/// compares with its tag. Raising it is optional; the encodings and gates below
/// it then go in the same change
/// ([ADR-0498](../../../../../../docs/adr/ADR-0498-the-link-speaks-back-to-the-last-release.md)).
pub const OLDEST: Version = Version(15);

/// The first version with [`ToProxy::Draining`](super::ToProxy::Draining).
pub(crate) const DRAINING: Version = Version(16);

/// The first version with [`ToProxy::Added`](super::ToProxy::Added).
pub(crate) const ADDED_ENTRIES: Version = Version(21);

/// The first version with [`PlayerCommand::OpenBook`].
const BOOKS: Version = Version(17);

/// The first version with [`PlayerCommand::ReadBook`].
const HELD_BOOKS: Version = Version(19);

/// The first version with [`PlayerCommand::Chat`] and signed chat in
/// [`ClientAction::Chat`](crate::model::ClientAction::Chat).
pub(crate) const SIGNED_CHAT: Version = Version(20);

/// The first version whose proxy shows a message of a command under its chat
/// type: an older one shows a signed one as public chat.
pub(crate) const COMMAND_CHAT: Version = Version(23);
/// The first version with [`PlayerCommand::ProxyTree`]: an older proxy takes no entry of a
/// plugin for its commands.
pub(crate) const PROXY_TREES: Version = Version(24);

/// The first version with [`PlayerCommand::TurnView`].
const TURN_VIEW: Version = Version(25);

/// The first version with [`PlayerCommand::ChatWords`].
const CHAT_WORDS: Version = Version(26);

/// The first version with [`PlayerCommand::PostEffects`].
const POST_EFFECTS: Version = Version(22);

/// The first version of a service link that carries chat.
pub(crate) const CHATTING: Version = Version(14);

/// The first version of a service link that carries private messages.
pub(crate) const WHISPERS: Version = Version(15);

/// The first version with [`ToProxy::Listed`] and [`ToProxy::Unlisted`].
pub(crate) const PLAYER_LIST: Version = Version(11);

/// The first version of a service link that asks a holder to give a player up.
pub(crate) const TAKEOVER: Version = Version(12);

/// The first version of a service link that shares the operators and bans.
pub(crate) const SHARING: Version = Version(10);

/// The first version of a service link with claims and releases.
pub(crate) const CLAIMS: Version = Version(9);

/// The first version of a service link that takes writes.
pub(crate) const WRITES: Version = Version(8);

/// The first version of a service link that takes calls of cluster-scope contracts.
pub(crate) const CALLS: Version = Version(13);

/// The most cluster calls of one link that wait for their answer. A game
/// instance keeps to it, and the service instance ends a link that does not.
pub(crate) const OPEN_CALLS: usize = 256;

/// The first version with [`ToProxy::Player`] and [`ToProxy::PlayerGone`].
pub(crate) const OTHER_PROXIES: Version = Version(4);

/// The first version with [`PlayerCommand::SystemMessage`].
const SYSTEM_MESSAGES: Version = Version(2);

/// The first version with [`PlayerCommand::Vanished`].
const VANISHED: Version = Version(3);

/// The first version with [`PlayerCommand::Outline`].
const OUTLINES: Version = Version(5);

/// The first version with [`Click::Plugin`](crate::model::Click::Plugin) in a message.
const MESSAGE_CLICKS: Version = Version(6);

/// The first version with [`Menu::screen`](crate::model::Menu::screen).
const MENU_SCREENS: Version = Version(7);

/// Whether a proxy on a link of `version` can read `command`.
pub(crate) fn has_command(version: Version, command: &PlayerCommand) -> bool {
    let since = match command {
        PlayerCommand::SystemMessage { .. } => SYSTEM_MESSAGES,
        PlayerCommand::Vanished(_) => VANISHED,
        PlayerCommand::Outline(..) => OUTLINES,
        PlayerCommand::OpenBook(_) => BOOKS,
        PlayerCommand::ReadBook(_) => HELD_BOOKS,
        PlayerCommand::DeleteChat(_) => COMMAND_CHAT,
        PlayerCommand::PostEffects(_) => POST_EFFECTS,
        PlayerCommand::TurnView(_) => TURN_VIEW,
        PlayerCommand::ChatWords(_) => CHAT_WORDS,
        PlayerCommand::OpenMenu(menu) if menu.screen.is_some() => MENU_SCREENS,
        PlayerCommand::Message(text) if text.has_plugin_click() => MESSAGE_CLICKS,
        _ => return true,
    };
    version >= since
}
