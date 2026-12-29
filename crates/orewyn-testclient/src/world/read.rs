//! Reading what the instance shows.

use super::{
    ClientError, Clientbound, Duration, NetError, Pending, Seen, TestClient, changes, markup,
    simple,
};
use crate::tools::testclient::protocol::generated::play::clientbound::{
    UpdateAdvancements, UpdateTags,
};

impl TestClient {
    /// Reads play packets until a world change, a system message or a
    /// disconnect, answering keep-alives. `None` when `time` runs out.
    ///
    /// # Errors
    ///
    /// Fails on a closed connection or a bad packet.
    pub async fn next_seen(&mut self, time: Duration) -> Result<Option<Seen>, ClientError> {
        let deadline = tokio::time::Instant::now() + time;
        let mut pending: Option<Pending> = None;
        let (mut subtitle, mut times) = (String::new(), (10, 70, 20));
        loop {
            let Some(packet) = self.next_play_by(deadline).await? else {
                return Ok(None);
            };
            match packet {
                Clientbound::StartConfiguration(_) => return Ok(Some(Seen::Reconfigure)),
                Clientbound::AwardStats(a) => {
                    let stats = a.stats.iter();
                    let stats = stats.map(|s| (s.stat.stat_type.0, s.stat.value.0, s.value.0));
                    return Ok(Some(Seen::Statistics(stats.collect())));
                }
                Clientbound::UpdateTags(t) => return Ok(Some(tags(&t))),
                Clientbound::UpdateAdvancements(a) => {
                    if let Some(seen) = advancements(&a) {
                        return Ok(Some(seen));
                    }
                }
                Clientbound::SetTitlesAnimation(a) => times = (a.fade_in, a.stay, a.fade_out),
                Clientbound::SetSubtitleText(s) => subtitle = markup(&s.text),
                Clientbound::SetTitleText(t) => {
                    return Ok(Some(Seen::Title {
                        title: markup(&t.text),
                        subtitle: core::mem::take(&mut subtitle),
                        times,
                    }));
                }
                Clientbound::Respawn(r) => {
                    pending = Some((r.spawn.dimension.to_string(), None, false));
                }
                Clientbound::PlayerPosition(p) if pending.is_some() => {
                    self.accept_position(&p).await?;
                    let pos = &p.change.position;
                    if let Some(w) = pending.as_mut() {
                        let turned = (p.change.y_rot, p.change.x_rot);
                        w.1 = Some(((pos.x, pos.y, pos.z), turned));
                    }
                }
                Clientbound::GameEvent(e) if e.event == 13 && pending.is_some() => {
                    if let Some((dimension, Some((position, rotation)), _)) = pending.take() {
                        return Ok(Some(Seen::Respawn {
                            dimension,
                            position,
                            rotation,
                        }));
                    }
                }
                other => {
                    // A container or trade screen is clicked and closed like a plugin's menu.
                    if let Clientbound::OpenScreen(s) = &other {
                        self.menu = s.container_id.0;
                    }
                    crate::tools::testclient::message_click::keep(&mut self.message_click, &other);
                    crate::tools::testclient::merchant::keep(&mut self.merchant, &other);
                    let screen = crate::tools::testclient::inventory::seen(&other).or_else(|| {
                        let book = crate::tools::testclient::book::seen(&other);
                        book.filter(|_| self.recipe_book)
                    });
                    let menu = screen
                        .or_else(|| crate::tools::testclient::menu::seen(&mut self.menu, &other));
                    let written = self.written(&other);
                    let dialog =
                        || crate::tools::testclient::dialog::seen(&mut self.dialog, &other);
                    let menu = menu.or(written);
                    let chat = || self.chat.shown(&other);
                    let seen = menu
                        .or_else(dialog)
                        .or_else(chat)
                        .or_else(|| simple(&other));
                    if let Some(seen) = seen.filter(|s| changes(&mut self.view.affected, s)) {
                        return Ok(Some(seen));
                    }
                }
            }
        }
    }

    /// Every thing seen within `time`, in order. A connection that closes after something was
    /// seen ends the wait, and the next call fails.
    ///
    /// # Errors
    ///
    /// Fails on a closed connection or a bad packet.
    pub async fn seen_for(&mut self, time: Duration) -> Result<Vec<Seen>, ClientError> {
        let deadline = tokio::time::Instant::now() + time;
        let mut out = Vec::new();
        while let Some(left) = deadline.checked_duration_since(tokio::time::Instant::now()) {
            match self.next_seen(left).await {
                Ok(Some(s)) => out.push(s),
                Ok(None) => break,
                Err(ClientError::Net(NetError::Closed)) if !out.is_empty() => break,
                Err(e) => return Err(e),
            }
        }
        Ok(out)
    }
}

/// The tags of the packs that the client is told.
fn tags(packet: &UpdateTags) -> Seen {
    let all = packet.registries.iter().flat_map(|r| {
        let named = r.tags.iter().map(|t| t.name.to_string());
        let own = named.filter(|name| !name.starts_with("minecraft:"));
        own.map(move |name| format!("{}/{name}", r.registry))
    });
    Seen::Tags(all.collect())
}

/// What a change of the advancement screen shows.
fn advancements(a: &UpdateAdvancements) -> Option<Seen> {
    let shown = a.added.iter().filter(|p| {
        let display = p.advancement.display.as_ref();
        display.is_some_and(|d| d.show_toast)
    });
    let obtained = a.progress.iter().flat_map(|p| {
        let done = p.criteria.iter().filter(|c| c.obtained.is_some());
        done.map(|c| (p.id.as_str().to_owned(), c.name.as_str().to_owned()))
    });
    let toasts: Vec<String> = shown.map(|p| p.id.as_str().to_owned()).collect();
    let obtained: Vec<(String, String)> = obtained.collect();
    // A change that shows and obtains nothing is nothing a test can see.
    let changed = !toasts.is_empty() || !obtained.is_empty();
    changed.then_some(Seen::Advancements { toasts, obtained })
}
