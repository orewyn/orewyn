//! What a scene arranges for a player or another entity.

use orewyn::instance::Instance;

/// Gives `who` `count` of an item, such as `stick[damage=1]`: as `/give` writes it.
pub fn give(instance: &Instance, who: &str, item: &str, count: u8) {
    instance.command(&format!("scene give {who} {count} {item}"));
}

/// As [`give`], with what does not fit owned by `who`.
pub fn give_owned(instance: &Instance, who: &str, item: &str, count: u8) {
    instance.command(&format!("scene give-owned {who} {count} {item}"));
}

/// Gives `who` an item, with its count after a space if over one, such as `arrow 3`.
pub fn stack(instance: &Instance, who: &str, text: &str) {
    let counted = text
        .rsplit_once(' ')
        .and_then(|(item, count)| Some((item, count.parse().ok()?)));
    let (item, count) = counted.unwrap_or((text, 1));
    give(instance, who, item, count);
}

/// Replaces what one slot of `who` holds with an item: 45 is the off hand.
pub fn slot(instance: &Instance, who: &str, slot: u8, item: &str) {
    instance.command(&format!("scene slot {who} {slot} {item}"));
}

/// Takes every item of one kind from `who`, and logs `Removed <count> item(s)`.
pub fn take(instance: &Instance, who: &str, item: &str) {
    instance.command(&format!("scene take {who} {item}"));
}

/// Empties the inventory of `who`.
pub fn clear(instance: &Instance, who: &str) {
    instance.command(&format!("scene clear {who}"));
}

/// Sets `survival`, `creative`, `adventure` or `spectator`.
pub fn gamemode(instance: &Instance, who: &str, mode: &str) {
    instance.command(&format!("scene gamemode {who} {mode}"));
}

/// Unlocks a recipe for `who` with `give`, or locks it with `take`; `*` is every recipe.
pub fn recipe(instance: &Instance, who: &str, change: &str, id: &str) {
    instance.command(&format!("scene recipe {who} {change} {id}"));
}

/// Shows `who` a dialog of a data pack or of vanilla.
pub fn dialog(instance: &Instance, who: &str, id: &str) {
    instance.command(&format!("scene dialog {who} {id}"));
}

/// Adds experience points to `who`, or with `levels` whole levels.
pub fn experience(instance: &Instance, who: &str, amount: i32, levels: bool) {
    let unit = if levels { "levels" } else { "points" };
    instance.command(&format!("scene experience {who} {amount} {unit}"));
}

/// Sends `who` a chat message, or after `translate:` a text that its client translates.
pub fn tell(instance: &Instance, who: &str, message: &str) {
    instance.command(&format!("scene tell {who} {message}"));
}

/// Gives `who` an effect for `seconds`, or for ever with -1.
pub fn effect(instance: &Instance, who: &str, effect: &str, seconds: i32, amplifier: u8) {
    instance.command(&format!(
        "scene effect {who} {effect} {seconds} {amplifier}"
    ));
}

/// Takes one effect from `who`, or with an empty name every one.
pub fn cure(instance: &Instance, who: &str, effect: &str) {
    instance.command(&format!("scene cure {who} {effect}"));
}

/// Gives `who` a tag.
pub fn tag(instance: &Instance, who: &str, tag: &str) {
    instance.command(&format!("scene tag {who} {tag}"));
}

/// Kills `who`.
pub fn kill(instance: &Instance, who: &str) {
    instance.command(&format!("scene kill {who}"));
}
