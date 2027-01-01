# Moderation

Preview: this API can still change.

A moderator checks every text that a player types with one handler:

```rust,ignore
#[orewyn::handlers]
impl WordFilter {
    #[orewyn::moderate]
    fn check(&mut self, ctx: &mut Ctx, typed: &TypedText) -> Verdict {
        if typed.texts.iter().any(|t| t.contains("badword")) {
            return Verdict::refuse("That word is not allowed here.");
        }
        Verdict::Allow
    }
}
```

The manifest needs no `[plugin.events]` for these texts. The [wordfilter example](../../../test/plugins/wordfilter/README.md) censors a word list from its settings.

## What you get

`typed.player` is who wrote it, `typed.kind` is where, and `typed.texts` holds the text.

| `TextKind` | `texts` | Can be replaced |
|---|---|---|
| `Chat` | the message | yes |
| `Command` | the line without its `/` | no |
| `Sign` | the four lines | yes |
| `Book` | the pages, then the title when the book is signed | yes |
| `ItemName` | the name typed at an anvil | yes |
| `CreativeItem` | every text of an item from a creative client | no |
| `MenuField` | the text field of a plugin's menu, once for each key | no |
| `Dialog` | the text inputs and chosen options of a plugin's dialog | no |
| `SignEditor` | the lines of a plugin's sign editor | no |
| `CustomClick` | the payload, as SNBT, of a `custom` click that the client makes, as of a dialog of a data pack. A click on a sign carries no typed text | no |

`TextKind` gets new kinds in later versions. Handle them in a `_` arm, and build your plugin again to get them.

## What you answer

- `Verdict::Allow`: the text goes on.
- `Verdict::Replace(texts)`: these take its place, one for each of `typed.texts`. For a kind that cannot be replaced, or another number of texts, the text is refused. A text that is longer than its place allows is refused too.
- `Verdict::refuse(reason)`: the text goes nowhere, and the player reads the reason.

A plugin that subscribes by hand refuses with a reason in the same way: `Decisions::new().cancel().set_refusal("...")`.

## When your handler fails

The check is [required](events.md#a-check-that-must-answer). While your handler traps or misses its deadline, the text goes nowhere and the player is told. The plugin is never paused, and the instance does not start when it is on and does not load. Lines of the console need no answer, nor do commands without free text.

You cannot also use `#[orewyn::on]` for one of these events. `#[orewyn::react]` still works.

## Not covered yet

The text of a custom click has no `cancel` ([#3559](https://github.com/orewyn/orewyn/issues/3559)), nor does the text of a command block.
