//! HTTP requests on their way to the plugin that serves them
//! ([ADR-0232](../../../docs/adr/ADR-0232-plugins-serve-http-through-the-instance.md)).

use crate::model::{HttpCall, Input};
use orewyn_shared::world::http::{Request, Response};

use crate::kernel::slot::PluginSlot;
use crate::kernel::tick::State;
use crate::kernel::{HTTP_PERMISSION, HTTP_SENDER, HostMessage};

/// Headers that carry a secret: a recording holds no secret.
const SECRET: [&str; 3] = ["authorization", "cookie", "proxy-authorization"];

impl State {
    /// Puts a request into the inbox of the plugin whose prefix its path has.
    pub(crate) fn http_request(&mut self, call: HttpCall) {
        let HttpCall {
            mut request,
            answer,
        } = call;
        let found = self
            .slots
            .iter()
            .filter(|s| serves(s))
            .filter_map(|s| {
                let rest = below(s.id().as_str(), &request.path)?;
                Some((s.id().as_str().to_owned(), rest))
            })
            .min_by_key(|(_, rest)| rest.len());
        let Some((plugin, rest)) = found else {
            answer.send(Response::new(404));
            return;
        };
        let full = std::mem::replace(&mut request.path, rest);
        let Some(number) = self.worlds.http_wait(&plugin, answer) else {
            return;
        };
        // Noted only when delivered, so a replay has no refusal to repeat.
        self.note(|| Input::Http(Box::new(recorded(&request, &full))));
        self.inboxes.entry(plugin).or_default().push(HostMessage {
            from: HTTP_SENDER.to_owned(),
            seq: number,
            payload: orewyn_shared::world::db::encode(&request),
        });
    }
}

fn serves(slot: &PluginSlot) -> bool {
    !slot.pause.is_paused() && slot.manifest.permissions.request.contains(HTTP_PERMISSION)
}

/// The path below `/<namespace>/<name>`, for the plugin `namespace:name`.
fn below(id: &str, path: &str) -> Option<String> {
    let (namespace, name) = id.split_once(':')?;
    let rest = path
        .strip_prefix('/')?
        .strip_prefix(namespace)?
        .strip_prefix('/')?
        .strip_prefix(name)?;
    match rest {
        "" => Some("/".to_owned()),
        _ if rest.starts_with('/') => Some(rest.to_owned()),
        _ => None,
    }
}

fn recorded(request: &Request, full: &str) -> Request {
    let mut copy = request.clone();
    full.clone_into(&mut copy.path);
    for (name, value) in &mut copy.headers {
        if SECRET.contains(&name.as_str()) {
            "<redacted>".clone_into(value);
        }
    }
    copy
}

#[cfg(test)]
mod tests {
    use super::below;

    #[test]
    fn a_plugin_gets_only_paths_below_its_own_prefix() {
        assert_eq!(below("acme:shop", "/acme/shop").as_deref(), Some("/"));
        assert_eq!(
            below("acme:shop", "/acme/shop/mcp").as_deref(),
            Some("/mcp")
        );
        assert_eq!(below("acme:shop", "/acme/shopping"), None);
        assert_eq!(below("acme:shop", "/other/shop"), None);
    }
}
