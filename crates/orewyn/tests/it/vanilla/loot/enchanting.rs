//! The offers of the enchanting table against the vanilla server's own classes
//! (`reference/EnchantReference.java`, output in `reference/enchant.txt`).

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use std::path::Path;

use orewyn::vanilla::loot::Book;
use orewyn_shared::world::enchanting::{Enchanting, EnchantingTable};

const REFERENCE: &str = include_str!("../../../../reference/vanilla/enchant.txt");

fn book() -> Option<Book> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla/26.4.1");
    if !dir.join("data/minecraft/loot_table").is_dir() {
        eprintln!("data/vanilla/26.4.1 has no loot tables: run `cargo xtask extract-data`");
        return None;
    }
    Some(Book::new(dir))
}

#[test]
fn a_table_offers_what_vanilla_offers() {
    let Some(book) = book() else { return };
    for line in REFERENCE.lines() {
        let mut fields = line.split('\t');
        let on = Enchanting {
            item: fields.next().unwrap(),
            bookshelves: fields.next().unwrap().parse().unwrap(),
            seed: fields.next().unwrap().parse().unwrap(),
        };
        let offers = book.offers(on).unwrap();
        for (button, (offer, expected)) in offers.iter().zip(fields).enumerate() {
            let clue = offer
                .clue
                .map_or_else(|| "-".to_owned(), |(id, level)| format!("{id}:{level}"));
            let chosen = if offer.cost > 0 {
                book.chosen(on, button, offer.cost).unwrap()
            } else {
                Vec::new()
            };
            let chosen: Vec<String> = chosen
                .iter()
                .map(|(id, level)| format!("{id}={level}"))
                .collect();
            let chosen = if chosen.is_empty() {
                "-".to_owned()
            } else {
                chosen.join(",")
            };
            let got = format!("{} {clue} {chosen}", offer.cost);
            assert_eq!(got, expected, "button {button} of {line}");
        }
    }
}

#[test]
fn bookshelves_give_power_through_what_is_replaceable() {
    let Some(book) = book() else { return };
    assert!(book.gives_power("minecraft:bookshelf"));
    assert!(!book.gives_power("minecraft:chiseled_bookshelf"));
    assert!(book.passes_power("minecraft:air"));
    assert!(!book.passes_power("minecraft:stone"));
}
