use super::*;

fn source(path: &str, text: &str) -> Source {
    Source {
        path: path.to_owned(),
        text: text.to_owned(),
    }
}

#[test]
fn a_re_export_is_followed_to_its_array_positions() {
    let sdk = source(
        "crates/orewyn-sdk/src/lib.rs",
        "pub use orewyn_shared::nbt;
         pub use orewyn_shared::world::rays::{Ray, Gone};
         pub use orewyn_shared::world as chunks;",
    );
    let shared = [
        source(
            "crates/orewyn-shared/src/nbt.rs",
            "pub fn write(at: [i32; 3]) {} fn private(at: [i32; 3]) {}",
        ),
        source(
            "crates/orewyn-shared/src/world/rays/mod.rs",
            "pub struct Ray { pub from: Vec<[f64; 3]>, to: [f64; 3] }
             impl Ray { pub fn new(at: Vec3) -> (f32, f32) {} }
             pub struct Hit { pub at: [i32; 3] }",
        ),
    ];
    let mut problems = Vec::new();
    let mut found = BTreeSet::new();
    check(&[&sdk], &shared, &mut found, &mut problems).unwrap();
    let named: Vec<&str> = found.iter().map(|(item, _)| item.as_str()).collect();
    assert_eq!(
        named,
        [
            "Ray::from",
            "Ray::new",
            "nbt::write",
            "world::rays::Hit::at",
            "world::rays::Ray::from",
            "world::rays::Ray::new"
        ]
    );
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert!(problems[0].contains("world::rays::Gone"), "{problems:?}");
}
