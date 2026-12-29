//! `/muster` puts Ann and Bob on a team without friendly fire, which `/leave` takes Bob
//! out of, `/shout` talks to, `/roster` reads and `/disband` removes; `/mine` and `/unmine`
//! show one player a team of its own with Bob on it. `/repaint` styles the team's texts and
//! `/rewrite` writes each team back as it was read, without friendly fire. `/deaths` sets who
//! reads that a member of the team died, which `/mourners` reads;
//! `/slay` kills whoever runs it.
//!
//! `/setup` shows Ann's kills in the sidebar, `/report` says what the plugin reads, `/own`
//! and `/back` give one player a sidebar of its own and take it away, and `/use` enables a
//! trigger and uses it twice. `/decorate` sets the criterion, number formats and display name
//! of Ann's kills, which `/looks` reads. `/mark <entities>` scores each of them and
//! puts it on a team. `/holders` and `/holder` answer with the score holders that they are
//! given.
#![no_std]

extern crate alloc;

use alloc::format;
use alloc::string::String;

use orewyn::display;
use orewyn::prelude::*;
use orewyn::scoreboard::{DisplaySlot, NumberFormat, Objective, Team, Who};

#[orewyn::plugin]
#[derive(Default)]
struct Scores;

#[orewyn::handlers]
impl Scores {
    #[orewyn::command("setup")]
    fn setup(&mut self, ctx: &mut Ctx, _cmd: &Command) -> Result<(), Error> {
        ctx.set_objective("kills", &Objective::new("Kills"))?;
        ctx.set_objective("vote", &Objective::new("Vote").trigger())?;
        ctx.set_score("Ann", "kills", 1)?;
        ctx.add_score("Ann", "kills", 2)?;
        ctx.set_score_display(&DisplaySlot::Sidebar, "kills")?;
        Ok(())
    }

    #[orewyn::command("report")]
    fn report(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        let player = cmd.player()?;
        let kills = ctx.score("Ann", "kills")?.map(|s| s.value);
        let vote = ctx.score("Ann", "vote")?;
        let shown = ctx.score_display(&DisplaySlot::Sidebar)?;
        let held = ctx.scores("kills")?;
        let names = ctx.objectives()?;
        let names: alloc::vec::Vec<_> = names.iter().map(|o| o.name.as_str()).collect();
        let line = format!(
            "{kills:?} {:?} {shown:?} {held:?} {names:?}",
            vote.map(|s| (s.value, s.enabled)),
        );
        ctx.tell(player, &line)?;
        Ok(())
    }

    /// Styles the objective and Ann's score, and reads both back.
    #[orewyn::command("decorate")]
    fn decorate(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        ctx.set_objective_criterion("kills", "playerKillCount")?;
        ctx.set_objective_format("kills", Some(&NumberFormat::Blank))?;
        ctx.set_objective_auto_update("kills", true)?;
        ctx.set_score_name("Ann", "kills", Some(&Text::from("Queen Ann")))?;
        let fixed = NumberFormat::Fixed(Text::from("many").color("gold"));
        ctx.set_score_format("Ann", "kills", Some(&fixed))?;
        ctx.set_objective("kills", &Objective::new("Slain"))?;
        ctx.tell(cmd.player()?, "decorated")?;
        Ok(())
    }

    #[orewyn::command("looks")]
    fn looks(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        let objective = ctx.objective("kills")?.map(|o| {
            let title = o.title.plain_text();
            (title, o.criterion, o.number_format, o.auto_update)
        });
        let score = ctx.score_looks("Ann", "kills")?.map(|l| {
            let name = l.name.map(|n| n.plain_text());
            let fixed = match l.number_format {
                Some(NumberFormat::Fixed(text)) => Some(text.plain_text()),
                _ => None,
            };
            (name, fixed)
        });
        ctx.tell(cmd.player()?, &format!("{objective:?} {score:?}"))?;
        Ok(())
    }

    #[orewyn::command("own")]
    fn own(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        ctx.sidebar(cmd.player()?, &Text::from("Mine"), &[Text::from("line")])?;
        Ok(())
    }

    #[orewyn::command("back")]
    fn back(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        ctx.clear_sidebar(cmd.player()?)?;
        Ok(())
    }

    #[orewyn::command("use")]
    fn use_trigger(&mut self, ctx: &mut Ctx, _cmd: &Command) -> Result<(), Error> {
        ctx.set_trigger("Ann", "vote", true)?;
        ctx.take_trigger_add("Ann", "vote", 5)?;
        ctx.take_trigger_add("Ann", "vote", 5)?;
        Ok(())
    }

    #[orewyn::command("holders <who:score_holders>")]
    fn holders(&mut self, _ctx: &mut Ctx, _cmd: &Command, who: &[String]) -> String {
        format!("{who:?}")
    }

    #[orewyn::command("holder <who:score_holder>")]
    fn holder(&mut self, _ctx: &mut Ctx, _cmd: &Command, who: &str) -> String {
        who.into()
    }

    #[orewyn::command("mark <who:entities>")]
    fn mark(
        &mut self,
        ctx: &mut Ctx,
        _cmd: &Command,
        who: &[orewyn::cmd::Entity],
    ) -> Result<(), Error> {
        who.iter()
            .try_for_each(|one| ctx.set_score(&one.uuid.to_string(), "kills", 7))?;
        ctx.set_instance_team("marked", &Team::new())?;
        who.iter()
            .try_for_each(|one| ctx.add_team_member("marked", &one.uuid.to_string()))?;
        Ok(())
    }

    #[orewyn::command("muster")]
    fn muster(&mut self, ctx: &mut Ctx, _cmd: &Command) -> Result<(), Error> {
        let red = Team::new().prefix("[Red] ").color("red").no_friendly_fire();
        ctx.set_instance_team("red", &red)?;
        ctx.add_team_member("red", "Ann")?;
        ctx.add_team_member("red", "Bob")
    }

    #[orewyn::command("leave")]
    fn leave(&mut self, ctx: &mut Ctx, _cmd: &Command) -> Result<(), Error> {
        ctx.remove_team_member("Bob")
    }

    #[orewyn::command("shout")]
    fn shout(&mut self, ctx: &mut Ctx, _cmd: &Command) -> Result<(), Error> {
        ctx.send_team_message("red", "red only")
    }

    #[orewyn::command("roster")]
    fn roster(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        let teams = ctx.instance_teams()?;
        let teams: alloc::vec::Vec<_> = teams
            .iter()
            .map(|t| (t.name.as_str(), t.color.as_str(), t.friendly_fire))
            .collect();
        let line = format!(
            "{teams:?} {:?} {:?}",
            ctx.team_of("Ann")?,
            ctx.team_members("red")?,
        );
        ctx.tell(cmd.player()?, &line)?;
        Ok(())
    }

    #[orewyn::command("repaint")]
    fn repaint(&mut self, ctx: &mut Ctx, _cmd: &Command) -> Result<(), Error> {
        let gold = Team::new()
            .prefix(Text::plain("[Gold] ").color("gold").bold())
            .suffix(Text::plain(" *").color("aqua"));
        ctx.set_instance_team("red", &gold)
    }

    /// Writes each team back with one option changed.
    #[orewyn::command("rewrite")]
    fn rewrite(&mut self, ctx: &mut Ctx, _cmd: &Command) -> Result<(), Error> {
        for info in ctx.instance_teams()? {
            ctx.set_instance_team(&info.name, &info.team().no_friendly_fire())?;
        }
        Ok(())
    }

    /// Sets who reads that a member of the red team died.
    #[orewyn::command("deaths <who:word>")]
    fn deaths(&mut self, ctx: &mut Ctx, _cmd: &Command, who: &str) -> Result<(), Error> {
        let who = match who {
            "never" => Who::Nobody,
            "own" => Who::OwnTeam,
            "others" => Who::OtherTeams,
            _ => Who::Everyone,
        };
        let red = Team::new().death_messages(who);
        ctx.set_instance_team("red", &red)
    }

    /// Says what the plugin reads of it.
    #[orewyn::command("mourners")]
    fn mourners(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        for info in ctx.instance_teams()? {
            let line = format!("{} {:?}", info.name, info.death_messages);
            ctx.tell(cmd.player()?, &line)?;
        }
        Ok(())
    }

    /// Kills whoever runs it.
    #[orewyn::command("slay")]
    fn slay(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        ctx.damage_player(cmd.player()?, "generic_kill", 1000.0)
    }

    #[orewyn::command("disband")]
    fn disband(&mut self, ctx: &mut Ctx, _cmd: &Command) -> Result<(), Error> {
        ctx.remove_instance_team("red")
    }

    #[orewyn::command("mine")]
    fn mine(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        let team = display::Team::new().member("Bob");
        ctx.team(cmd.player()?, "own", &team)?;
        Ok(())
    }

    #[orewyn::command("unmine")]
    fn unmine(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        ctx.remove_team(cmd.player()?, "own")?;
        Ok(())
    }

    #[orewyn::command("drop")]
    fn drop_all(&mut self, ctx: &mut Ctx, _cmd: &Command) -> Result<(), Error> {
        ctx.remove_objective("kills")?;
        Ok(())
    }
}
