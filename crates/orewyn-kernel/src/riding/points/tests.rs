//! The seats against what a vanilla server of version 26.4.1 reports: a summoned vehicle
//! with passengers, and the `Pos` of each less that of the vehicle (`vanilla.json`).

use serde::Deserialize;

use super::{Build, Carrier, Seat, feet};
use crate::kernel::entities::sizes::living_size;

#[derive(Deserialize)]
struct Kind {
    r#type: String,
    #[serde(default)]
    baby: bool,
    #[serde(default)]
    sits: bool,
    size: Option<u8>,
}

#[derive(Deserialize)]
struct Case {
    vehicle: Kind,
    rider: Kind,
    index: usize,
    aboard: usize,
    feet: [f64; 3],
}

fn build(kind: &Kind) -> Build<'_> {
    let baby = if kind.baby { 0.5 } else { 1.0 };
    let scale = kind.size.map_or(baby, f64::from);
    let (width, height, _) = living_size(&kind.r#type).unwrap_or_default();
    Build {
        name: &kind.r#type,
        baby: kind.baby,
        scale,
        width: f64::from(width) * scale,
        height: f64::from(height) * scale,
    }
}

fn carrier(kind: &Kind) -> Carrier<'_> {
    let name = kind.r#type.as_str();
    match name {
        "camel" | "camel_husk" => Carrier::Camel {
            baby: kind.baby,
            sits: kind.sits,
        },
        "minecart" => Carrier::Minecart,
        _ if name.ends_with("_boat") || name.ends_with("_raft") => Carrier::Boat {
            raft: name.ends_with("_raft"),
            chest: name.contains("_chest_"),
        },
        _ => Carrier::Body(build(kind)),
    }
}

#[test]
fn riders_sit_where_vanilla_seats_them() {
    let cases: Vec<Case> = serde_json::from_str(include_str!("vanilla.json")).unwrap();
    let wrong: Vec<String> = cases
        .iter()
        .filter_map(|case| {
            let seat = Seat {
                index: case.index,
                aboard: case.aboard,
            };
            let (vehicle, rider) = (carrier(&case.vehicle), build(&case.rider));
            let ours = feet(vehicle, Some(rider), seat, 0.0);
            let off = (0..3).any(|a| (ours[a] - case.feet[a]).abs() > 1e-3);
            off.then(|| {
                let names = (&case.vehicle.r#type, &case.rider.r#type);
                let babies = (case.vehicle.baby, case.rider.baby);
                format!("{names:?} {babies:?} {:?} not {ours:?}", case.feet)
            })
        })
        .collect();
    assert!(wrong.is_empty(), "{} wrong: {wrong:#?}", wrong.len());
}
