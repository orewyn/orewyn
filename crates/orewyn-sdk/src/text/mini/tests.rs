use super::*;

fn colors(t: &Text) -> Vec<Option<&str>> {
    t.0.iter().map(|s| s.color.as_deref()).collect()
}

#[test]
fn nested_colours_restore_the_outer_one() {
    let t = mini("<red>a<blue>b</blue>c</red>d");
    assert_eq!(colors(&t), [Some("red"), Some("blue"), Some("red"), None]);
}

#[test]
fn closing_an_outer_tag_closes_inner_ones() {
    let t = mini("<b>bold<i>both</b>none");
    assert_eq!(t.0.iter().map(|s| s.style).collect::<Vec<_>>(), [1, 3, 0]);
}

#[test]
fn aliases_close_each_other() {
    let t = mini("<b>x</bold>y<c:#00ff00>z</color>w");
    assert_eq!(t.0[0].style, style::BOLD);
    assert_eq!(colors(&t), [None, None, Some("#00ff00"), None]);
}

#[test]
fn reset_closes_everything() {
    let t = mini("<red><u>a<reset>b");
    assert_eq!((t.0[1].color.as_deref(), t.0[1].style), (None, 0));
}

#[test]
fn unknown_tags_and_escapes_stay_as_text() {
    assert_eq!(mini("<pink>1 < 2 \\<b>").plain_text(), "<pink>1 < 2 <b>");
    assert_eq!(mini("<gradient:red>x").plain_text(), "<gradient:red>x");
    assert_eq!(mini("a</>b").plain_text(), "a</>b");
}

#[test]
fn gradient_keeps_inner_styles() {
    let t = mini("<gradient:#000000:#ffffff>a<b>b</b>c</gradient>");
    assert_eq!(t.plain_text(), "abc");
    assert_eq!(
        colors(&t),
        [Some("#000000"), Some("#808080"), Some("#ffffff")]
    );
    assert_eq!(t.0[1].style, style::BOLD);
}

#[test]
fn an_unclosed_gradient_ends_with_the_text() {
    let t = mini("<gradient:red:blue>ab");
    assert_eq!(t.0.len(), 2);
}

#[test]
fn a_gradient_after_plain_text_starts_at_its_tag() {
    let t = mini("ab<gradient:#000000:#ffffff>cd</gradient>");
    assert_eq!(colors(&t), [None, Some("#000000"), Some("#ffffff")]);
    assert_eq!(t.0[0].text, "ab");
}
