use alloc::string::String;

use super::*;

const O: BlockPos = BlockPos::new(0, 0, 0);
const CLASSIC: Font = Font::classic();

fn built_ins() -> [(&'static str, Font); 4] {
    [
        (include_str!("../../fonts/tiny.font"), Font::tiny()),
        (include_str!("../../fonts/pixel.font"), Font::pixel()),
        (include_str!("../../fonts/serif.font"), Font::serif()),
        (include_str!("../../fonts/banner.font"), Font::banner()),
    ]
}

#[test]
fn every_built_in_font_parses_and_draws_printable_ascii() {
    for (source, font) in built_ins() {
        assert_eq!(Font::parse(source), Ok(font.clone()));
        let missing = font.pixels("?", Spacing::Proportional);
        for c in ('!'..='~').filter(|c| *c != '?') {
            let drawn = font.pixels(c.encode_utf8(&mut [0; 4]), Spacing::Proportional);
            assert_ne!(drawn, missing, "{c}");
            assert_ne!(drawn, Ok(Vec::new()), "{c}");
        }
        assert_eq!(font.pixels(" ", Spacing::Fixed), Ok(Vec::new()));
    }
}

#[test]
fn a_parsed_glyph_lands_where_its_art_says() {
    let font = Font::parse("// a corner\nL #./##").unwrap();
    assert_eq!(
        font.pixels("LL", Spacing::Proportional),
        Ok(alloc::vec![(0, 0), (3, 0), (0, 1), (1, 1), (3, 1), (4, 1)])
    );
}

#[test]
fn fixed_spacing_uses_the_widest_glyph() {
    let font = Font::parse("i #\nm #####").unwrap();
    assert_eq!(font.width("ii", Spacing::Fixed), Ok(11));
    assert_eq!(font.width("ii", Spacing::Proportional), Ok(3));
}

#[test]
fn missing_characters_fall_back() {
    let font = Font::parse("A #\n? ##").unwrap();
    let draw = |t| font.pixels(t, Spacing::Proportional);
    assert_eq!(draw("a"), draw("A"));
    assert_eq!(draw("b"), draw("?"));
    assert_eq!(draw(" "), Ok(Vec::new()));
    let bare = Font::parse("A ###").unwrap();
    assert_eq!(bare.width("b", Spacing::Proportional), Ok(2));
}

#[test]
fn bad_fonts_name_the_line() {
    let at = |source| Font::parse(source).map_err(|e| (e.line, e.problem));
    assert_eq!(at(""), Err((0, Problem::Empty)));
    assert_eq!(at("A"), Err((1, Problem::Syntax)));
    assert_eq!(at("A #x"), Err((1, Problem::Pixel)));
    assert_eq!(at("A ##/#"), Err((1, Problem::Ragged)));
    assert_eq!(at("A "), Err((1, Problem::Size)));
    assert_eq!(at("A #\nB #/#"), Err((2, Problem::Height)));
    assert_eq!(at("A #\nA ."), Err((2, Problem::Duplicate)));
    let wide: String = core::iter::once("A ").chain(["#"; 33]).collect();
    assert_eq!(at(&wide), Err((1, Problem::Size)));
    let tall: String = core::iter::once("A #").chain(["/#"; 32]).collect();
    assert_eq!(at(&tall), Err((1, Problem::Size)));
    let many: String = ('\u{100}'..)
        .take(MAX_GLYPHS + 1)
        .flat_map(|c| [c, ' ', '#', '\n'])
        .collect();
    assert_eq!(at(&many), Err((MAX_GLYPHS + 1, Problem::TooMany)));
}

#[test]
fn a_space_is_three_columns() {
    assert_eq!(CLASSIC.width(" ", Spacing::Proportional), Ok(3));
    assert_eq!(CLASSIC.width("  ", Spacing::Fixed), Ok(16));
}

#[test]
fn proportional_i_is_narrow() {
    let i = CLASSIC.width("i", Spacing::Proportional).unwrap();
    let m = CLASSIC.width("m", Spacing::Proportional).unwrap();
    assert!(i < m && i <= 4);
    // One empty column between two characters.
    assert_eq!(CLASSIC.width("ii", Spacing::Proportional), Ok(2 * i + 1));
}

#[test]
fn pixels_come_in_reading_order() {
    let px = CLASSIC.pixels("AB", Spacing::Fixed).unwrap();
    assert!(px.windows(2).all(|w| (w[0].1, w[0].0) < (w[1].1, w[1].0)));
    assert!(px.iter().all(|(c, r)| *c < 16 && *r < CLASSIC.height()));
}

#[test]
fn unknown_characters_draw_a_question_mark() {
    assert_eq!(
        CLASSIC.pixels("\u{2603}", Spacing::Fixed),
        CLASSIC.pixels("?", Spacing::Fixed)
    );
    assert_ne!(
        CLASSIC.pixels("\u{e9}", Spacing::Fixed),
        CLASSIC.pixels("?", Spacing::Fixed)
    );
}

#[test]
fn south_text_runs_east_and_down() {
    let b = CLASSIC
        .render("|", O, Facing::South, 1, Spacing::Fixed)
        .unwrap();
    assert!(b.iter().all(|p| p.z == 0 && p.x >= 0 && p.y <= 0));
}

#[test]
fn north_text_is_mirrored_for_the_other_side() {
    let draw = |f| CLASSIC.render("L", O, f, 1, Spacing::Fixed).unwrap();
    let (s, n) = (draw(Facing::South), draw(Facing::North));
    assert!(s.iter().zip(&n).all(|(a, b)| a.x == -b.x && a.y == b.y));
}

#[test]
fn floor_text_lies_flat() {
    let b = CLASSIC
        .render("A", O, Facing::Up, 2, Spacing::Fixed)
        .unwrap();
    assert!(b.iter().all(|p| p.y == 0 && p.z >= 0));
    assert_eq!(
        b.len(),
        4 * CLASSIC.pixels("A", Spacing::Fixed).unwrap().len()
    );
}

#[test]
fn limits_fail_fast() {
    let long: String = core::iter::repeat_n('a', MAX_CHARS + 1).collect();
    assert!(CLASSIC.pixels(&long, Spacing::Fixed).is_err());
    for scale in [0, MAX_SCALE + 1] {
        assert!(
            CLASSIC
                .render("a", O, Facing::Up, scale, Spacing::Fixed)
                .is_err()
        );
    }
}
