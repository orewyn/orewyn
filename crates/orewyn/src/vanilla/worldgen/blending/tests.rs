use super::data::cell;
use super::order::iteration_order;

#[test]
fn a_column_sits_on_an_edge_of_its_chunk() {
    let cells: Vec<(i32, i32)> = (0..16).map(cell).collect();
    let west_then_north = [(3, 0), (2, 0), (1, 0), (0, 0), (0, 1), (0, 2), (0, 3)];
    assert_eq!(cells[..7], west_then_north);
    let south_then_east = [
        (0, 4),
        (1, 4),
        (2, 4),
        (3, 4),
        (4, 4),
        (4, 3),
        (4, 2),
        (4, 1),
        (4, 0),
    ];
    assert_eq!(cells[7..], south_then_east);
}

/// What Java's `Long2ObjectOpenHashMap` gives for the same keys.
#[test]
fn old_chunks_come_in_the_order_of_vanillas_map() {
    assert_eq!(iteration_order(&[]), Vec::<usize>::new());
    // The zero key comes first.
    assert_eq!(iteration_order(&[(1, 0), (0, 0)])[0], 1);
}
