//! Full profiles for plugins, with skins. An answer is kept for a while, so
//! that a repeat asks nobody and the service's limits are not reached.

use std::collections::BTreeMap;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use orewyn_shared::world::profiles::{Answer, Found};
use uuid::Uuid;

use super::Names;
use crate::model::{ManagedPlayer, ProfileSource, Who};
use crate::net::auth::session::{Profile, SessionError};

/// A skin that changed shows after this long.
const FOUND_FOR: Duration = Duration::from_secs(600);
/// A name that was free may be taken soon.
const UNKNOWN_FOR: Duration = Duration::from_secs(60);
const MAX_KEPT: usize = 1000;

/// The answers kept, by the name in lower case or the ID.
#[derive(Debug, Default)]
pub(super) struct Kept(Mutex<BTreeMap<String, (Instant, Answer)>>);

fn key(who: &Who) -> String {
    match who {
        Who::Name(name) => name.to_ascii_lowercase(),
        // Longer than any name.
        Who::Id(id) => id.to_string(),
    }
}

impl Kept {
    fn get(&self, key: &str, now: Instant) -> Option<Answer> {
        let kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let (until, answer) = kept.get(key)?;
        (now < *until).then(|| answer.clone())
    }

    fn put(&self, key: String, answer: &Answer, now: Instant) {
        let lasts = match answer {
            Answer::Found(_) => FOUND_FOR,
            Answer::Unknown => UNKNOWN_FOR,
            // The next call asks again.
            Answer::Unavailable => return,
        };
        let mut kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if kept.len() >= MAX_KEPT {
            kept.retain(|_, (until, _)| now < *until);
        }
        if kept.len() >= MAX_KEPT {
            // ponytail: a full table of fresh answers is dropped whole; evict
            // the oldest when an instance asks for that many players.
            kept.clear();
        }
        kept.insert(key, (now + lasts, answer.clone()));
    }
}

fn found(profile: Profile) -> Answer {
    let skin = profile
        .properties
        .into_iter()
        .find(|p| p.name == "textures")
        .and_then(|p| Some((p.value, p.signature?)));
    // A line break would move the fields of the answer.
    let clean = |s: &str| !s.contains('\n');
    Answer::Found(Found {
        id: profile.id.to_string(),
        name: profile.name.replace('\n', ""),
        skin: skin.filter(|(v, s)| clean(v) && clean(s)),
    })
}

impl Names {
    async fn id_of(&self, name: &str) -> Result<Option<Uuid>, SessionError> {
        let cached = self.cache.players().get(name);
        if let Some(player) = cached {
            return Ok(Some(player.id));
        }
        let Some((id, name)) = self.service.by_name(name).await? else {
            return Ok(None);
        };
        if self.online {
            self.cache.add(ManagedPlayer { id, name }, &self.runtime);
        }
        Ok(Some(id))
    }

    async fn ask(&self, who: &Who) -> Result<Option<Profile>, SessionError> {
        let id = match who {
            Who::Id(id) => Some(*id),
            Who::Name(name) => self.id_of(name).await?,
        };
        match id {
            Some(id) => self.service.by_id(id).await,
            None => Ok(None),
        }
    }
}

impl ProfileSource for Names {
    fn profile(&self, who: Who, done: Box<dyn FnOnce(Answer) + Send>) {
        let Some(names) = self.this.upgrade() else {
            return;
        };
        // Never answer on the caller's thread: it is the tick's, and `done`
        // waits for room in a queue that only the tick empties.
        self.runtime.spawn(async move {
            let key = key(&who);
            let answer = if let Some(kept) = names.profiles.get(&key, names.clock.now()) {
                kept
            } else {
                let answer = match names.ask(&who).await {
                    Ok(Some(profile)) => found(profile),
                    Ok(None) => Answer::Unknown,
                    Err(e) => {
                        tracing::warn!(exception.message = %e, "a profile was not looked up");
                        Answer::Unavailable
                    }
                };
                names.profiles.put(key, &answer, names.clock.now());
                answer
            };
            // It may wait, so it gets a thread that may.
            tokio::task::spawn_blocking(move || done(answer));
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::{Clock as _, SystemClock};

    #[test]
    fn an_answer_is_kept_for_a_while_and_a_failure_is_not() {
        let kept = Kept::default();
        let now = SystemClock.now();
        kept.put("a".into(), &Answer::Unknown, now);
        kept.put("b".into(), &Answer::Unavailable, now);
        assert_eq!(kept.get("a", now), Some(Answer::Unknown));
        assert_eq!(kept.get("a", now + UNKNOWN_FOR), None);
        assert_eq!(kept.get("b", now), None);
        for n in 0..=MAX_KEPT {
            kept.put(n.to_string(), &Answer::Unknown, now);
        }
        assert!(kept.0.lock().is_ok_and(|k| k.len() <= MAX_KEPT));
    }
}
