//! What a text holds inside the parts of its spans.

use super::{Click, Content, Hover, Text};

impl Text {
    /// The characters that the text carries: its words and everything in its
    /// parts, such as hover texts and commands. Limits on a length count these.
    #[must_use]
    pub fn carried_chars(&self) -> usize {
        let count = |s: &str| s.chars().count();
        let mut n = 0;
        for span in &self.spans {
            n += count(&span.text);
            let Some(extra) = span.extra.as_deref() else {
                continue;
            };
            n += match &extra.click {
                Some(Click::Run(v) | Click::Suggest(v) | Click::Url(v) | Click::Copy(v)) => {
                    count(v)
                }
                Some(Click::Plugin(click)) => count(&click.data),
                None => 0,
            };
            if let Some(Hover::Text(shown)) = &extra.hover {
                n += shown.carried_chars();
            }
            if let Content::Translate(with) = &extra.content {
                n += with.iter().map(Self::carried_chars).sum::<usize>();
            }
            n += extra.insertion.as_deref().map_or(0, count);
            n += extra.font.as_deref().map_or(0, count);
        }
        n
    }

    /// The first item of a hover, at any depth, that `known` does not have.
    #[must_use]
    pub fn unknown_item(&self, known: &dyn Fn(&str) -> bool) -> Option<&str> {
        self.spans.iter().find_map(|span| {
            let extra = span.extra.as_deref()?;
            let shown = match &extra.hover {
                Some(Hover::Item { id, .. }) => (!known(id)).then_some(id.as_str()),
                Some(Hover::Text(text)) => text.unknown_item(known),
                None => None,
            };
            shown.or_else(|| match &extra.content {
                Content::Translate(with) => with.iter().find_map(|t| t.unknown_item(known)),
                Content::Literal | Content::Keybind => None,
            })
        })
    }
}
