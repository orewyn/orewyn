//! The beardifier against the vanilla server's own class (`reference/StructureReference.java`).

use super::tests::{REFERENCE, number};
use super::{Adaptation, BBox, Beardifier, Junction, Rigid};

/// The beardifier's values for each adaptation, to the last bit.
#[test]
fn beardifier_matches_vanilla() {
    let mut beard = None;
    let mut samples = 0;
    for line in REFERENCE.lines() {
        let f: Vec<&str> = line.split(' ').collect();
        match f[0] {
            "beard" => {
                let n: Vec<i32> = f[2..].iter().map(|s| number(s)).collect();
                let adaptation = match f[1] {
                    "bury" => Adaptation::Bury,
                    "beard_thin" => Adaptation::BeardThin,
                    "beard_box" => Adaptation::BeardBox,
                    _ => Adaptation::Encapsulate,
                };
                let rigid = Rigid {
                    bbox: BBox {
                        min: [n[0], n[1], n[2]],
                        max: [n[3], n[4], n[5]],
                    },
                    adaptation,
                    ground_level_delta: n[6],
                };
                let junction = Junction {
                    x: n[7],
                    ground_y: n[8],
                    z: n[9],
                    delta_y: 0,
                    other_rigid: true,
                };
                beard = Beardifier::new(vec![rigid], vec![junction]);
            }
            "sample" => {
                let beard = beard.as_ref().expect("a beard line first");
                let value = beard.sample(number(f[1]), number(f[2]), number(f[3]));
                assert_eq!(value.to_bits(), number(f[4]).cast_unsigned(), "{line}");
                samples += 1;
            }
            _ => {}
        }
    }
    assert_eq!(samples, 160);
}
