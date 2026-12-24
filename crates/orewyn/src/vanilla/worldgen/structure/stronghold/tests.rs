use orewyn_shared::world::structures::SavedPiece;

use super::layout;

fn saved(chunk: (i32, i32)) -> Vec<(&'static str, [i32; 6])> {
    layout(12_345, chunk)
        .iter()
        .filter_map(|p| match p.save()? {
            SavedPiece::Coded(piece) => Some((piece.id, piece.bounding_box)),
            SavedPiece::Jigsaw(_) => None,
        })
        .collect()
}

#[test]
fn every_stronghold_has_one_portal_room_and_no_overlapping_rooms() {
    for chunk in [(0, 0), (90, -40), (-120, 77), (5, 130)] {
        let pieces = saved(chunk);
        assert_eq!(pieces, saved(chunk), "the same layout every time");
        assert_eq!(pieces[0].0, "minecraft:shstart");
        let portals = pieces.iter().filter(|p| p.0 == "minecraft:shpr").count();
        assert_eq!(portals, 1, "{chunk:?}");
        for (i, (id, a)) in pieces.iter().enumerate() {
            // A filler corridor reaches into the room that is in its way.
            for (_, b) in pieces[i + 1..]
                .iter()
                .filter(|(other, _)| *id != "minecraft:shfc" && *other != "minecraft:shfc")
            {
                let apart = (0..3).any(|x| a[x + 3] < b[x] || b[x + 3] < a[x]);
                assert!(apart, "{chunk:?}: {a:?} meets {b:?}");
            }
            assert!(a[4] <= 63 - 10, "{chunk:?}: under the sea");
        }
    }
}
