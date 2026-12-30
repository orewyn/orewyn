//! The message argument of a command, which the client signs
//! ([ADR-2623](../../../../../../docs/adr/ADR-2623-command-messages-are-signed.md)).

use super::{Signing, message, sign};
use crate::edge::context::EdgeContext;
use crate::edge::states::relay::Relay;
use crate::model::ChatMessage;
use crate::model::command::message_argument;
use crate::net::auth::chat::Signature;
use crate::protocol::generated::play::serverbound::ChatCommandSigned;

/// Vanilla's notice for a command whose message has no signature that holds.
pub(crate) const UNSIGNED: &str = "chat.disabled.invalid_command_signature";

impl Relay {
    /// The message of a command line, with the signature that `signed` holds
    /// for it, or the translation key that tells the player why the command
    /// does not run. `None` for a line without a message argument.
    pub(crate) fn command(
        &mut self,
        ctx: &EdgeContext,
        line: &str,
        signed: Option<&ChatCommandSigned>,
        last_seen: &[Signature],
    ) -> Result<Option<Box<ChatMessage>>, &'static str> {
        if ctx.settings.chat.is_none() {
            return Ok(None);
        }
        let found = message_argument(&self.tree, line);
        let signatures = signed.map_or(&[][..], |c| &*c.argument_signatures);
        let signature = found.and_then(|(name, _)| {
            let own = signatures.iter().find(|s| &*s.name == name);
            own.map(|s| &s.signature.bytes)
        });
        // The client signed links that nothing here checks.
        let unchecked = signatures.len() - usize::from(signature.is_some());
        let Some((_, text)) = found else {
            self.pass_over(unchecked);
            return Ok(None);
        };
        let proof = match (signed, signature, &mut self.chain) {
            (Some(command), Some(signature), Some(chain)) => {
                let body = Signing {
                    text,
                    timestamp: command.timestamp,
                    salt: command.salt,
                    signature: Some(signature),
                };
                Some(Box::new(
                    sign(chain, &body, last_seen, ctx.clock.wall()).map_err(|_| UNSIGNED)?,
                ))
            }
            _ if ctx.enforces_secure_chat() => return Err(UNSIGNED),
            _ => None,
        };
        self.pass_over(unchecked);
        Ok(Some(Box::new(message(text, proof))))
    }

    fn pass_over(&mut self, links: usize) {
        if let Some(chain) = &mut self.chain {
            chain.skip(links);
        }
    }
}
