//! The words that plugins add to the chat suggestions of the client
//! ([ADR-3734](../../../../docs/adr/ADR-3734-plugins-add-chat-suggestion-words.md)).

use crate::protocol::generated::play::clientbound::CustomChatCompletions;
use crate::protocol::generated::types::ChatCompletionAction;
use crate::protocol::{BoundedString, PrefixedVec, marker};

use crate::edge::error::EdgeError;
use crate::edge::io::Io;
use crate::edge::states::control::Control;

impl Control {
    /// Puts these words in place of what the client holds.
    pub(super) async fn chat_words(
        &mut self,
        io: &mut Io<marker::Play>,
        words: Vec<String>,
    ) -> Result<(), EdgeError> {
        self.plugin_words = !words.is_empty();
        let entries = words.iter().map(|w| BoundedString::truncated(w)).collect();
        io.send(&CustomChatCompletions {
            action: ChatCompletionAction::Set,
            entries: PrefixedVec::new(entries)
                .map_err(|e| EdgeError::Setup(format!("chat words: {e}")))?,
        })
        .await?;
        Ok(())
    }

    /// Takes the words off a client that leaves this instance.
    pub(super) async fn clear_chat_words(
        &mut self,
        io: &mut Io<marker::Play>,
    ) -> Result<(), EdgeError> {
        if self.plugin_words {
            self.chat_words(io, Vec::new()).await?;
        }
        Ok(())
    }
}
