use super::*;

#[test]
fn a_cell_outside_the_grid_is_blocked_and_takes_no_value() {
    let mut grid = Grid::new();
    for (x, y) in [(-1, 0), (0, -1), (SIZE, 0), (0, SIZE)] {
        grid.set(x, y, CORRIDOR);
        assert_eq!(grid.get(x, y), BLOCKED, "{x} {y}");
    }
}
