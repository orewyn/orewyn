use super::*;
use crate::model::item::ItemKind;

fn one(id: i32) -> Ingredient {
    [id].into()
}

fn stack(id: i32, count: u8) -> ItemStack {
    let kind = Arc::new(ItemKind::plain("minecraft:test", id, 64));
    ItemStack::new(&kind, count).unwrap()
}

fn made(recipes: &Recipes, grid: &[Option<i32>], width: usize) -> Option<(i32, u8)> {
    let made = recipes.craft(grid, width)?;
    Some((made.kind.id, made.count))
}

#[test]
fn shaped_recipes_match_anywhere_and_mirrored() {
    // An axe: two of 1 over a stick 2.
    let recipes = Recipes {
        shaped: vec![Shaped {
            width: 2,
            pattern: vec![Some(one(1)), Some(one(1)), Some(one(2)), None],
            result: stack(9, 1),
        }],
        ..Recipes::default()
    };
    let grid = |cells: [i32; 9]| cells.map(|c| (c != 0).then_some(c));
    for cells in [[1, 1, 0, 2, 0, 0, 0, 0, 0], [0, 0, 0, 0, 1, 1, 0, 0, 2]] {
        assert_eq!(made(&recipes, &grid(cells), 3), Some((9, 1)), "{cells:?}");
    }
    assert_eq!(made(&recipes, &grid([1, 1, 0, 0, 0, 2, 0, 0, 0]), 3), None);
    assert_eq!(made(&recipes, &grid([1, 1, 1, 2, 0, 0, 0, 0, 0]), 3), None);
}

#[test]
fn shapeless_recipes_need_each_ingredient_once() {
    let recipes = Recipes {
        shapeless: vec![Shapeless {
            ingredients: vec![[1, 2].into(), one(1)],
            result: stack(5, 4),
        }],
        ..Recipes::default()
    };
    assert_eq!(
        made(&recipes, &[Some(1), None, None, Some(2)], 2),
        Some((5, 4))
    );
    assert_eq!(made(&recipes, &[Some(2), Some(2)], 2), None);
    assert_eq!(made(&recipes, &[Some(1)], 2), None);
}

#[test]
fn many_alike_ingredients_are_matched_fast() {
    let ingredients: Vec<Ingredient> = (0..30).map(|i| [1, 100 + i].into()).collect();
    let mut items = vec![1; 29];
    items.push(2);
    assert!(!covers(&ingredients, &items));
    items[29] = 100;
    assert!(covers(&ingredients, &items));
}

#[test]
fn an_added_recipe_wins_over_a_vanilla_one() {
    let recipe = |result| Shapeless {
        ingredients: vec![one(1)],
        result: stack(result, 1),
    };
    let recipes = Recipes {
        shapeless: vec![recipe(2)],
        added: Grids {
            shaped: Vec::new(),
            shapeless: vec![recipe(3)],
        },
        ..Recipes::default()
    };
    assert_eq!(made(&recipes, &[Some(1)], 1), Some((3, 1)));
}
