use super::{BBox, Direction, Frame};

#[test]
fn local_coordinates_follow_the_orientation() {
    let bbox = BBox {
        min: [10, 20, 30],
        max: [14, 25, 38],
    };
    let cases = [
        (Some(Direction::North), [11, 22, 35]),
        (Some(Direction::South), [11, 22, 33]),
        (Some(Direction::West), [11, 22, 31]),
        (Some(Direction::East), [13, 22, 31]),
        (None, [1, 2, 3]),
    ];
    for (facing, want) in cases {
        let frame = Frame::new(bbox, facing, 0);
        assert_eq!(frame.world([1, 2, 3]), want, "{facing:?}");
    }
}

#[test]
fn an_oriented_box_swaps_width_and_depth() {
    let north = Frame::oriented_box([0, 0, 0], Direction::North, [5, 4, 9]);
    let east = Frame::oriented_box([0, 0, 0], Direction::East, [5, 4, 9]);
    assert_eq!((north.max, east.max), ([4, 3, 8], [8, 3, 4]));
}
