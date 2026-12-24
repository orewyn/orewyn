//! The test plugin of the parts of a text: clicks, hovers, translations,
//! key bindings, fonts and shadows.

use orewyn::prelude::*;
use orewyn::text::Rgb;

use crate::joined;

/// Shows each player who joins a message, a title and a menu that use every
/// part of a text, and says what the host refuses.
#[orewyn::plugin(id = "test:richtext")]
pub struct RichText;

#[orewyn::handlers(id = "test:richtext")]
impl RichText {
    #[orewyn::on_world("orewyn:world/player-entered")]
    fn entered(&mut self, ctx: &mut Ctx, event: &WorldEvent) {
        if !joined(event) {
            return;
        }
        let p = event.player;
        let line = text!("run")
            .run_command("/spawn")
            .hover(text!("Go home"))
            .then(text!("ask").suggest_command("/msg "))
            .then(text!("web").open_url("https://example.org"))
            .then(text!("copy").copy_to_clipboard("seed"))
            .then(text!("gem").hover_item("diamond", 3))
            .then(text!("Ann").insertion("Ann").font("uniform"))
            .then(text!("dim").shadow(Rgb(0x11, 0x22, 0x33), 0xff))
            .then(Text::translate("death.attack.lava", [text!("Ann")]))
            .then(Text::keybind("key.jump"));
        let _ = ctx.tell_styled(p, &line);
        let title = text!("Hello").run_command("/a");
        let subtitle = Text::keybind("key.sneak");
        let _ = ctx.title(p, &title, &subtitle, [5, 40, 5]);
        let name = text!("Map").hover(text!("Open").font("alt"));
        let menu = Menu::new(1, Text::translate("container.enderchest", []))
            .item(0, MenuItem::new("paper").name(name));
        let _ = ctx.open_menu(p, 1, &menu);
        let bad = [
            text!("x").open_url("file:///etc/passwd"),
            text!("x").hover_item("no_such_item", 1),
        ];
        for text in bad {
            if let Err(e) = ctx.tell_styled(p, &text) {
                let _ = ctx.tell(p, &format!("{e}"));
            }
        }
    }
}
