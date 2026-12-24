use super::*;
use crate::model::{Click, Extra, Span};
use crate::protocol::{Identifier, LengthPrefixed, NbtCompound, OptionalNbt};

fn button(uses: u16, plugin: &str) -> Span {
    let click = Click::Plugin(Box::new(PluginClick {
        plugin: plugin.into(),
        id: 7,
        data: "duel".into(),
        uses,
        millis: 1000,
        token: 99,
    }));
    Span {
        text: "[Accept]".into(),
        extra: Some(Box::new(Extra {
            click: Some(click),
            ..Extra::default()
        })),
        ..Span::default()
    }
}

/// The number that the client would send for each span.
fn offered(clicks: &mut MessageClicks, spans: Vec<Span>, now: Instant) -> Vec<i64> {
    let mut text = Text { spans };
    clicks.offer(&mut text, now);
    let mut out = Vec::new();
    text.each_plugin_click(&mut |c| out.push(c.token));
    out
}

fn click(token: i64) -> CustomClickAction {
    let payload = NbtCompound::new().with(CLICK_TOKEN, Nbt::Long(token));
    CustomClickAction {
        id: Identifier::new(CLICK_ID).unwrap(),
        payload: LengthPrefixed(OptionalNbt(Some(Nbt::Compound(payload)))),
    }
}

#[test]
fn a_click_is_taken_as_often_and_as_long_as_offered() {
    let now = Instant::now();
    let mut clicks = MessageClicks::default();
    let tokens = offered(&mut clicks, vec![button(2, "a:b"), button(2, "a:b")], now);
    // Both spans of one button share the number and its uses.
    assert_eq!(tokens, [1, 1]);
    assert_eq!(clicks.clicked(&click(1), now).map(|c| c.id), Some(7));
    assert!(clicks.clicked(&click(1), now).is_some());
    assert!(clicks.clicked(&click(1), now).is_none());
    let late = offered(&mut clicks, vec![button(1, "a:b")], now).remove(0);
    let after = now + Duration::from_secs(1);
    assert!(clicks.clicked(&click(late), after).is_none());
    assert!(clicks.clicked(&click(late), now).is_none());
}

#[test]
fn another_connection_and_a_text_of_no_plugin_get_nothing() {
    let now = Instant::now();
    let mut ann = MessageClicks::default();
    let token = offered(&mut ann, vec![button(1, "a:b")], now).remove(0);
    assert!(
        MessageClicks::default()
            .clicked(&click(token), now)
            .is_none()
    );
    assert_eq!(offered(&mut ann, vec![button(1, "")], now), [0]);
}

#[test]
fn a_client_holds_only_so_many_clicks() {
    let now = Instant::now();
    let mut clicks = MessageClicks::default();
    for _ in 0..=MAX_OFFERS {
        offered(&mut clicks, vec![button(1, "a:b")], now);
    }
    assert_eq!(clicks.offers.len(), MAX_OFFERS);
    assert!(clicks.clicked(&click(1), now).is_none());
}
