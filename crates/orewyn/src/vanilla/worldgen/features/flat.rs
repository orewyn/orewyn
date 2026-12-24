//! `FlatLevelGeneratorSettings.adjustGenerationSettings`: what a flat world decorates with.

use orewyn_shared::world::preset::Flat;

/// The indices of `GenerationStep.Decoration` that the adjustment names.
const LAKES: usize = 1;
const UNDERGROUND_STRUCTURES: usize = 3;
const SURFACE_STRUCTURES: usize = 4;

const LAVA_LAKES: [&str; 2] = [
    "minecraft:lake_lava_underground",
    "minecraft:lake_lava_surface",
];

/// The features of each step for the biome of a flat world, from the biome's own `lists`.
pub(super) fn adjust(flat: &Flat, lists: &[Vec<String>]) -> Vec<Vec<String>> {
    let mut steps = vec![Vec::new(); lists.len().max(LAKES + 1)];
    if flat.lakes {
        steps[LAKES] = LAVA_LAKES.map(str::to_owned).to_vec();
    }
    // A world of air alone is decorated only as the void.
    let void = flat.layers.iter().all(|l| l.block == "minecraft:air");
    if flat.features && (!void || flat.biome == "minecraft:the_void") {
        for (i, features) in lists.iter().enumerate() {
            let taken = i == UNDERGROUND_STRUCTURES
                || i == SURFACE_STRUCTURES
                || (flat.lakes && i == LAKES);
            if !taken {
                steps[i].extend(features.iter().cloned());
            }
        }
    }
    steps
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lists() -> Vec<Vec<String>> {
        (0..6).map(|i| vec![format!("step{i}")]).collect()
    }

    #[test]
    fn features_off_leaves_only_the_lakes() {
        let mut flat = Flat::default();
        assert!(adjust(&flat, &lists()).iter().all(Vec::is_empty));
        flat.lakes = true;
        assert_eq!(adjust(&flat, &lists())[LAKES], LAVA_LAKES);
    }

    #[test]
    fn features_on_drops_the_structure_steps() {
        let flat = Flat {
            features: true,
            ..Flat::default()
        };
        let got: Vec<String> = adjust(&flat, &lists()).concat();
        assert_eq!(got, ["step0", "step1", "step2", "step5"]);
    }
}
