use super::*;

const O: BlockPos = BlockPos::new(0, 0, 0);

#[test]
fn a_space_is_three_columns() {
    assert_eq!(width(" ", Spacing::Proportional), Ok(3));
    assert_eq!(width("  ", Spacing::Fixed), Ok(16));
}

#[test]
fn proportional_i_is_narrow() {
    let i = width("i", Spacing::Proportional).unwrap();
    let m = width("m", Spacing::Proportional).unwrap();
    assert!(i < m && i <= 4);
    // One empty column between two characters.
    assert_eq!(width("ii", Spacing::Proportional), Ok(2 * i + 1));
}

#[test]
fn pixels_come_in_reading_order() {
    let px = pixels("AB", Spacing::Fixed).unwrap();
    assert!(px.windows(2).all(|w| (w[0].1, w[0].0) < (w[1].1, w[1].0)));
    assert!(px.iter().all(|(c, r)| *c < 16 && *r < HEIGHT));
}

#[test]
fn unknown_characters_draw_a_question_mark() {
    assert_eq!(
        pixels("\u{2603}", Spacing::Fixed),
        pixels("?", Spacing::Fixed)
    );
    assert_ne!(
        pixels("\u{e9}", Spacing::Fixed),
        pixels("?", Spacing::Fixed)
    );
}

#[test]
fn south_text_runs_east_and_down() {
    let b = render("|", O, Facing::South, 1, Spacing::Fixed).unwrap();
    assert!(b.iter().all(|p| p.z == 0 && p.x >= 0 && p.y <= 0));
}

#[test]
fn north_text_is_mirrored_for_the_other_side() {
    let s = render("L", O, Facing::South, 1, Spacing::Fixed).unwrap();
    let n = render("L", O, Facing::North, 1, Spacing::Fixed).unwrap();
    assert!(s.iter().zip(&n).all(|(a, b)| a.x == -b.x && a.y == b.y));
}

#[test]
fn floor_text_lies_flat() {
    let b = render("A", O, Facing::Up, 2, Spacing::Fixed).unwrap();
    assert!(b.iter().all(|p| p.y == 0 && p.z >= 0));
    assert_eq!(b.len(), 4 * pixels("A", Spacing::Fixed).unwrap().len());
}

#[test]
fn limits_fail_fast() {
    let long: alloc::string::String = core::iter::repeat_n('a', MAX_CHARS + 1).collect();
    assert!(pixels(&long, Spacing::Fixed).is_err());
    assert!(render("a", O, Facing::Up, 0, Spacing::Fixed).is_err());
    assert!(render("a", O, Facing::Up, MAX_SCALE + 1, Spacing::Fixed).is_err());
}
