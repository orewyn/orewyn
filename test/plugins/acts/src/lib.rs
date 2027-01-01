//! The test plugins of the acts of a player (issue #1600): one hears them, one stops them
//! and one hears every click with `interact`.
#![no_std]

use orewyn::prelude::*;

mod checked;

use checked::CheckedActs;

/// Says each act.
#[orewyn::plugin(id = "test:acts-see")]
#[derive(Default)]
pub(crate) struct SeeActs;

/// Refuses each act.
#[orewyn::plugin(id = "test:acts-stop")]
#[derive(Default)]
pub(crate) struct StopActs;

/// Traps when it is asked about the texts of an item.
#[orewyn::plugin(id = "test:acts-fail")]
#[derive(Default)]
pub(crate) struct FailActs;

/// Writes its own text into a sign and a book.
#[orewyn::plugin(id = "test:acts-change")]
#[derive(Default)]
pub(crate) struct ChangeActs;

/// Says each click and step, refuses those with a blaze rod in hand, and clicks on a block
/// with an ender pearl.
#[orewyn::plugin(id = "test:interact")]
#[derive(Default)]
pub(crate) struct Interact {
    /// What a handler that decides saw: it can tell nothing itself.
    saw: Vec<(PlayerHandle, String)>,
}

/// `experience` in chat gives ten points.
fn give(ctx: &mut Ctx, r: &Reaction<PlayerChat>) {
    if r.event.message == "experience" {
        let _ = ctx.give_experience(r.event.player, 10);
    }
}

fn stop<E: Cancellable>() -> Decisions<E> {
    Decisions::new().cancel()
}

#[orewyn::handlers(id = "test:acts-see")]
impl SeeActs {
    #[orewyn::react("orewyn:player/chat")]
    fn chat(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerChat>) {
        give(ctx, r);
    }

    #[orewyn::react("orewyn:player/step-on-block")]
    fn step(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerStepOnBlock>) {
        let e = r.event;
        let _ = ctx.tell(e.player, &format!("step {}", e.block_id));
    }

    #[orewyn::react("orewyn:player/edit-sign")]
    fn sign(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerEditSign>) {
        let e = r.event;
        let _ = ctx.tell(e.player, &format!("sign {}", e.lines[0]));
    }

    #[orewyn::react("orewyn:player/edit-book")]
    fn book(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerEditBook>) {
        let e = r.event;
        let title = e.title.as_deref().unwrap_or("-");
        let _ = ctx.tell(e.player, &format!("book {} {title}", e.pages.len()));
    }

    #[orewyn::react("orewyn:player/rename-item")]
    fn rename(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerRenameItem>) {
        let e = r.event;
        let _ = ctx.tell(e.player, &format!("rename {}", e.name));
    }

    #[orewyn::react("orewyn:player/take-lectern-book")]
    fn lectern(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerTakeLecternBook>) {
        let e = r.event;
        let _ = ctx.tell(e.player, &format!("lectern {}", e.item));
    }

    #[orewyn::react("orewyn:player/enchant-item")]
    fn enchant(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerEnchantItem>) {
        let e = r.event;
        let _ = ctx.tell(e.player, &format!("enchant {} {}", e.button, e.cost));
    }

    #[orewyn::react("orewyn:player/experience")]
    fn experience(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerExperience>) {
        let e = r.event;
        let _ = ctx.tell(e.player, &format!("experience {} {:?}", e.amount, e.cause));
    }

    #[orewyn::react("orewyn:player/creative-text")]
    fn creative(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerCreativeText>) {
        let e = r.event;
        let what = if e.dropped { "drop" } else { "put" };
        let _ = ctx.tell(e.player, &format!("{what} {}", e.texts.join("|")));
    }

    #[orewyn::react("orewyn:player/held-slot")]
    fn held(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerHeldSlot>) {
        let e = r.event;
        let _ = ctx.tell(e.player, &format!("slot {}", e.slot));
    }
}

#[orewyn::handlers(id = "test:acts-stop")]
impl StopActs {
    #[orewyn::react("orewyn:player/chat")]
    fn chat(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerChat>) {
        give(ctx, r);
    }

    #[orewyn::on("orewyn:player/step-on-block")]
    fn step(&mut self, _: &mut Ctx, _: &PlayerStepOnBlock) -> Decisions<PlayerStepOnBlock> {
        stop()
    }

    #[orewyn::on("orewyn:player/edit-sign")]
    fn sign(&mut self, _: &mut Ctx, _: &PlayerEditSign) -> Decisions<PlayerEditSign> {
        stop()
    }

    #[orewyn::on("orewyn:player/edit-book")]
    fn book(&mut self, _: &mut Ctx, _: &PlayerEditBook) -> Decisions<PlayerEditBook> {
        stop()
    }

    #[orewyn::on("orewyn:player/rename-item")]
    fn rename(&mut self, _: &mut Ctx, _: &PlayerRenameItem) -> Decisions<PlayerRenameItem> {
        stop()
    }

    #[orewyn::on("orewyn:player/take-lectern-book")]
    fn lectern(
        &mut self,
        _: &mut Ctx,
        _: &PlayerTakeLecternBook,
    ) -> Decisions<PlayerTakeLecternBook> {
        stop()
    }

    #[orewyn::on("orewyn:player/enchant-item")]
    fn enchant(&mut self, _: &mut Ctx, _: &PlayerEnchantItem) -> Decisions<PlayerEnchantItem> {
        stop()
    }

    #[orewyn::on("orewyn:player/experience")]
    fn experience(&mut self, _: &mut Ctx, _: &PlayerExperience) -> Decisions<PlayerExperience> {
        stop()
    }

    #[orewyn::on("orewyn:player/creative-text")]
    fn creative(&mut self, _: &mut Ctx, _: &PlayerCreativeText) -> Decisions<PlayerCreativeText> {
        stop()
    }

    #[orewyn::on("orewyn:player/held-slot")]
    fn held(&mut self, _: &mut Ctx, _: &PlayerHeldSlot) -> Decisions<PlayerHeldSlot> {
        stop()
    }

    #[orewyn::on("orewyn:player/swing")]
    fn swing(&mut self, _: &mut Ctx, _: &PlayerSwing) -> Decisions<PlayerSwing> {
        stop()
    }
}

#[orewyn::handlers(id = "test:acts-fail")]
impl FailActs {
    #[orewyn::on("orewyn:player/creative-text")]
    fn creative(&mut self, _: &mut Ctx, _: &PlayerCreativeText) -> Decisions<PlayerCreativeText> {
        panic!("a trap over the texts of an item")
    }
}

#[orewyn::handlers(id = "test:acts-change")]
impl ChangeActs {
    #[orewyn::react("orewyn:player/chat")]
    fn chat(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerChat>) {
        give(ctx, r);
    }

    /// A check that traps on `crash...` and never ends on `stall`.
    #[orewyn::on("orewyn:player/rename-item")]
    fn rename(&mut self, _: &mut Ctx, e: &PlayerRenameItem) -> Decisions<PlayerRenameItem> {
        assert!(!e.name.starts_with("crash"), "crashed as asked");
        while e.name == "stall" {
            core::hint::spin_loop();
        }
        Decisions::new().set_name("ours")
    }

    #[orewyn::on("orewyn:player/edit-sign")]
    fn sign(&mut self, _: &mut Ctx, _: &PlayerEditSign) -> Decisions<PlayerEditSign> {
        Decisions::new().set_lines(vec![String::from("ours")])
    }

    #[orewyn::on("orewyn:player/edit-book")]
    fn book(&mut self, _: &mut Ctx, _: &PlayerEditBook) -> Decisions<PlayerEditBook> {
        Decisions::new()
            .set_pages(vec![String::from("ours")])
            .set_title("Ours")
    }

    #[orewyn::on("orewyn:player/experience")]
    fn experience(&mut self, _: &mut Ctx, _: &PlayerExperience) -> Decisions<PlayerExperience> {
        Decisions::new().set_amount(3)
    }
}

#[orewyn::handlers(id = "test:interact")]
impl Interact {
    #[orewyn::tick]
    fn say(&mut self, ctx: &mut Ctx) {
        for (player, line) in core::mem::take(&mut self.saw) {
            let _ = ctx.tell(player, &line);
        }
    }

    #[orewyn::interact]
    fn interact(&mut self, _: &mut Ctx, e: &PlayerInteract) -> Decisions<PlayerInteract> {
        let short = |id: &Option<String>| {
            id.as_deref()
                .map_or("-", |s| s.trim_start_matches("minecraft:"))
                .to_owned()
        };
        let hand = match e.hand {
            Some(Hand::Main) => "main",
            Some(Hand::Off) => "off",
            None => "-",
        };
        self.saw.push((
            e.player,
            format!(
                "{:?} {hand} {} {} {}",
                e.action,
                short(&e.item),
                short(&e.block_id),
                e.point.map_or("-", |_| "point"),
            ),
        ));
        let on_block = e.action == InteractAction::RightClickBlock;
        let item = e.item.as_deref();
        if item == Some("minecraft:blaze_rod") || on_block && item == Some("minecraft:ender_pearl")
        {
            stop()
        } else {
            Decisions::new()
        }
    }
}

orewyn::export!(
    SeeActs,
    StopActs,
    FailActs,
    ChangeActs,
    CheckedActs,
    Interact
);
