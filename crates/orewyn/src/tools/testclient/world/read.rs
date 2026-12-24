//! Reading what the instance shows.

use super::{
    AcceptTeleportation, ClientError, Clientbound, Duration, KeepAlive, NetError, Pending,
    PlayerLoaded, Seen, TestClient, markup, simple,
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
            let packet = match tokio::time::timeout_at(deadline, self.recv_play()).await {
                Err(_) => return Ok(None),
                Ok(p) => p?,
            };
            match packet {
                Clientbound::KeepAlive(k) => self.send_packet(&KeepAlive { id: k.id }).await?,
                Clientbound::StartConfiguration(_) => return Ok(Some(Seen::Reconfigure)),
                Clientbound::AwardStats(a) => {
                    let stats = a.stats.iter();
                    let stats = stats.map(|s| (s.stat.stat_type.0, s.stat.value.0, s.value.0));
                    return Ok(Some(Seen::Statistics(stats.collect())));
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
                    let pos = &p.change.position;
                    self.send_packet(&AcceptTeleportation {
                        id: p.id,
                        x: pos.x,
                        y: pos.y,
                        z: pos.z,
                        y_rot: p.change.y_rot,
                        x_rot: p.change.x_rot,
                    })
                    .await?;
                    self.send_packet(&PlayerLoaded).await?;
                    if let Some(w) = pending.as_mut() {
                        w.1 = Some((pos.x, pos.y, pos.z));
                    }
                }
                Clientbound::GameEvent(e) if e.event == 13 && pending.is_some() => {
                    if let Some((dimension, Some(position), _)) = pending.take() {
                        return Ok(Some(Seen::Respawn {
                            dimension,
                            position,
                            chunks_load_start: true,
                        }));
                    }
                }
                other => {
                    let screen = crate::tools::testclient::inventory::seen(&other)
                        .or_else(|| crate::tools::testclient::book::seen(&other));
                    let menu = screen
                        .or_else(|| crate::tools::testclient::menu::seen(&mut self.menu, &other));
                    let dialog =
                        || crate::tools::testclient::dialog::seen(&mut self.dialog, &other);
                    if let Some(seen) = menu.or_else(dialog).or_else(|| simple(&other)) {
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
