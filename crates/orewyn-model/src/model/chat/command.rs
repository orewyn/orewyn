//! A command line with its signed message, and how a message of a command
//! reaches a reader ([ADR-2623](../../../../docs/adr/ADR-2623-command-messages-are-signed.md)).

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{ChatForm, ChatLine, ChatMessage, ChatSender};
use crate::model::Text;

/// A command line, with what its player signed of it
/// ([ADR-2623](../../../docs/adr/ADR-2623-command-messages-are-signed.md)).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "LineWire", into = "LineWire")]
pub struct CommandLine {
    /// The line, without its `/`.
    pub line: String,
    /// The message argument, as the player sent it.
    pub said: Option<Box<ChatMessage>>,
}

impl<T: Into<String>> From<T> for CommandLine {
    fn from(line: T) -> Self {
        Self {
            line: line.into(),
            said: None,
        }
    }
}

/// The form of a [`CommandLine`] on the link and in a replay.
#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum LineWire {
    Line(String),
    Said {
        line: String,
        said: Box<ChatMessage>,
    },
}

impl From<LineWire> for CommandLine {
    fn from(wire: LineWire) -> Self {
        match wire {
            LineWire::Line(line) => line.into(),
            LineWire::Said { line, said } => Self {
                line,
                said: Some(said),
            },
        }
    }
}

impl From<CommandLine> for LineWire {
    fn from(line: CommandLine) -> Self {
        let CommandLine { line, said } = line;
        match said {
            None => Self::Line(line),
            Some(said) => Self::Said { line, said },
        }
    }
}

/// A chat type of vanilla for a message of a command.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChatKind {
    /// `minecraft:say_command`.
    Say,
    /// `minecraft:emote_command`, of `/me`.
    Emote,
    /// `minecraft:msg_command_incoming`, what the receiver of a private message reads.
    MessageIncoming,
    /// `minecraft:msg_command_outgoing`, what its sender reads.
    MessageOutgoing,
    /// `minecraft:team_msg_command_incoming`.
    TeamIncoming,
    /// `minecraft:team_msg_command_outgoing`.
    TeamOutgoing,
}

impl ChatKind {
    /// Every kind, in the order of their numbers.
    pub const ALL: [Self; 6] = [
        Self::Say,
        Self::Emote,
        Self::MessageIncoming,
        Self::MessageOutgoing,
        Self::TeamIncoming,
        Self::TeamOutgoing,
    ];

    /// The ID of the chat type, which is also its number in [`ChatKind::ALL`].
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Say => "minecraft:say_command",
            Self::Emote => "minecraft:emote_command",
            Self::MessageIncoming => "minecraft:msg_command_incoming",
            Self::MessageOutgoing => "minecraft:msg_command_outgoing",
            Self::TeamIncoming => "minecraft:team_msg_command_incoming",
            Self::TeamOutgoing => "minecraft:team_msg_command_outgoing",
        }
    }
}

/// A message of a command: the chat type that shows it and what goes into it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommandMessage {
    /// The chat type.
    pub kind: ChatKind,
    /// The name it shows.
    pub name: Text,
    /// The other side, which some types show.
    pub target: Option<Text>,
    /// The message as this reader gets it.
    pub content: String,
}

impl ChatLine {
    /// The line of a message of a command for one reader. `said` is the
    /// sender and their message as typed: the reader's client hears it as
    /// theirs only when `command` shows that text unchanged.
    #[must_use]
    pub fn of_command(command: CommandMessage, said: Option<(Uuid, ChatMessage)>) -> Self {
        let line = command.line();
        let by = said
            .filter(|(_, message)| message.text == command.content)
            .map(|(player, message)| {
                let form = ChatForm::Vanilla {
                    name: command.name.to_plain(),
                };
                Box::new(ChatSender {
                    player,
                    message,
                    form,
                })
            });
        Self {
            line,
            by,
            command: Some(Box::new(command)),
        }
    }
}

impl CommandMessage {
    /// The line as text, for the log and for a client without signed chat.
    fn line(&self) -> Text {
        let name = self.name.to_plain();
        let target = self.target.as_ref().map(Text::to_plain).unwrap_or_default();
        let content = &self.content;
        Text::plain(match self.kind {
            ChatKind::Say => format!("[{name}] {content}"),
            ChatKind::Emote => format!("* {name} {content}"),
            ChatKind::MessageIncoming => format!("{name} whispers to you: {content}"),
            ChatKind::MessageOutgoing => format!("You whisper to {target}: {content}"),
            ChatKind::TeamIncoming => format!("{target} <{name}> {content}"),
            ChatKind::TeamOutgoing => format!("-> {target} <{name}> {content}"),
        })
    }
}
