//! The links of the pause menu, in configuration and in play
//! ([ADR-0381](../../../../docs/adr/ADR-0381-plugins-set-server-links.md)).

use crate::protocol::generated::play::clientbound::ServerLinks;
use crate::protocol::generated::types::{KnownLinkType, ServerLink};
use crate::protocol::{BoundedString, Either, PrefixedVec, TextComponent, marker};

use crate::edge::context::EdgeContext;
use crate::edge::error::EdgeError;
use crate::edge::io::Io;
use crate::edge::states::control::Control;

/// The packet's form of `links`, as label and URL.
pub(super) fn wire(
    links: &[(String, String)],
) -> Result<PrefixedVec<ServerLink, 1_048_576>, EdgeError> {
    let links = links
        .iter()
        .map(|(label, url)| ServerLink {
            label: label_of(label),
            url: BoundedString::truncated(url),
        })
        .collect();
    PrefixedVec::new(links).map_err(|_| EdgeError::Setup("server links".into()))
}

/// A label the client translates, or the text as written.
fn label_of(label: &str) -> Either<KnownLinkType, TextComponent> {
    Either::Left(match label {
        "bug-report" => KnownLinkType::BugReport,
        "community-guidelines" => KnownLinkType::CommunityGuidelines,
        "support" => KnownLinkType::Support,
        "status" => KnownLinkType::Status,
        "feedback" => KnownLinkType::Feedback,
        "community" => KnownLinkType::Community,
        "website" => KnownLinkType::Website,
        "forums" => KnownLinkType::Forums,
        "news" => KnownLinkType::News,
        "announcements" => KnownLinkType::Announcements,
        other => return Either::Right(TextComponent::plain(other)),
    })
}

impl Control {
    /// Shows the links that plugins set; without any, those of the config,
    /// also an empty list, which takes away what the client shows.
    pub(super) async fn server_links(
        &mut self,
        io: &mut Io<marker::Play>,
        ctx: &EdgeContext,
        links: Option<Vec<(String, String)>>,
    ) -> Result<(), EdgeError> {
        self.plugin_links = links.is_some();
        send(io, links.as_deref().unwrap_or(&ctx.settings.server_links)).await
    }

    /// Takes a plugin's links off a client that leaves this instance: the
    /// next one sends only those that its config has.
    pub(super) async fn clear_links(&mut self, io: &mut Io<marker::Play>) -> Result<(), EdgeError> {
        if std::mem::take(&mut self.plugin_links) {
            send(io, &[]).await?;
        }
        Ok(())
    }
}

async fn send(io: &mut Io<marker::Play>, links: &[(String, String)]) -> Result<(), EdgeError> {
    io.send(&ServerLinks {
        links: wire(links)?,
    })
    .await
}
