//! The names that others have on this client in place of their account names
//! ([ADR-3541](../../../../../docs/adr/ADR-3541-a-nickname-is-the-name-that-others-get.md)).
//!
//! A client matches teams and numbers by the name in a player's profile, so a nickname
//! stands in for the account name in all of them. A name that someone wears as a
//! nickname is left out where anything else has it: a client keeps a name on one team,
//! and disconnects when told that it left a team it is not on.

use crate::protocol::generated::play::clientbound::ResetScore;
use crate::protocol::generated::types::TeamChange;
use crate::protocol::{BoundedString, PrefixedVec, marker};

use super::glow::glow_team;
use super::{Board, name, send};
use crate::edge::error::EdgeError;
use crate::edge::io::Io;

impl Board {
    /// What the client is told in place of `member`, or `None` while another wears it.
    ///
    /// `ponytail:` a scan of the nicknames for each name sent; keep the set of them when
    /// it shows in a profile.
    pub(super) fn wire<'a>(&'a self, member: &'a str) -> Option<&'a str> {
        if let Some(nickname) = self.aliases.get(member) {
            return Some(nickname);
        }
        let worn = self.aliases.values().any(|worn| worn == member);
        (!worn).then_some(member)
    }

    /// The members of a team as the client takes them.
    pub(super) fn players(
        &self,
        members: &[String],
    ) -> Result<PrefixedVec<BoundedString<32_767>, 1_048_576>, EdgeError> {
        let members = members.iter().filter_map(|m| self.wire(m));
        PrefixedVec::new(members.map(name).collect())
            .map_err(|_| EdgeError::Setup("too many team members".into()))
    }

    /// Moves what the client has of a player to another name.
    pub(super) async fn alias(
        &mut self,
        io: &mut Io<marker::Play>,
        account: String,
        nickname: Option<String>,
    ) -> Result<(), EdgeError> {
        let old = self.aliases.get(&account).cloned();
        let names: Vec<String> = [Some(account.clone()), old, nickname.clone()]
            .into_iter()
            .flatten()
            .collect();
        for member in &names {
            self.withdraw(io, member).await?;
        }
        match nickname {
            Some(nickname) => self.aliases.insert(account, nickname),
            None => self.aliases.remove(&account),
        };
        for member in &names {
            self.put_back(io, member).await?;
        }
        Ok(())
    }

    /// Takes a name off its team and takes its numbers away.
    async fn withdraw(&self, io: &mut Io<marker::Play>, member: &str) -> Result<(), EdgeError> {
        let Some(wire) = self.wire(member) else {
            return Ok(());
        };
        if self.owns(member) {
            send(io, &glow_team(wire), TeamChange::Remove).await?;
        } else if let Some((home, _)) = self.home(member) {
            let players = self.players(&[member.to_owned()])?;
            send(io, home, TeamChange::Leave { players }).await?;
        }
        io.send(&ResetScore {
            owner: name(wire),
            objective_name: None,
        })
        .await
    }

    /// Puts a name back on its team, with the numbers that a plugin shows. Those of the
    /// instance the kernel sends again.
    async fn put_back(&self, io: &mut Io<marker::Play>, member: &str) -> Result<(), EdgeError> {
        if self.wire(member).is_none() {
            return Ok(());
        }
        if self.owns(member) {
            self.send_own_team(io, member, true).await?;
        } else if let Some((home, _)) = self.home(member) {
            let players = self.players(&[member.to_owned()])?;
            send(io, home, TeamChange::Join { players }).await?;
        }
        for (&slot, scores) in &self.scores {
            if let Some(&score) = scores.get(member) {
                self.set_score(io, slot, member, score).await?;
            }
        }
        Ok(())
    }
}
