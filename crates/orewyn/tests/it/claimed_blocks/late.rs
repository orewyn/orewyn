//! A claim call that sleeps past the hard deadline: the tick takes the blocks of the world
//! back, what the handler sets later is refused, and the plugin goes on
//! ([ADR-0649](../../../../../docs/adr/ADR-0649-a-call-in-step-never-keeps-the-tick.md)).

use crate::common::clock;
use orewyn_shared::world::behaviour::{DispenseAnswer, Held};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use orewyn::instance::{Instance, WorldProviders};
use orewyn::kernel::{
    Answer, CartState, ClaimedBlocks, ClaimedCart, ClickAt, Doused, Footstep, HeldCall, Lent,
    PluginFault, PluginInstance, Question, Strike, StrikeOutcome, TickInput, TickOutput,
    TrapSignal, WeatherColumn,
};
use orewyn::plugin::BlockHook;
use orewyn::plugin::contracts::Handle;
use orewyn::plugin::host::{NativeContext, NativePlugin};

use crate::common::building::{joined, state, state_of};
use crate::common::flat::Flat;
use crate::common::inventory::Player;
use crate::common::logs;
use crate::common::plugins::{config, stage};
use crate::common::scene;

use super::{Field, WHEAT, extra, sees};

/// What the plugin found when it woke: whether each set was refused.
type Refused = Arc<Mutex<Vec<bool>>>;

struct Sleeper(Refused);

impl Sleeper {
    fn sleep_and_set(&self, level: &Lent, at: u64) {
        #[allow(clippy::disallowed_methods, reason = "a slow plugin")]
        clock::blocking::sleep(Duration::from_secs(1));
        let set = level.with(|l| l.set(l.world(), at, 1, 3));
        self.0.lock().unwrap().push(set.is_err());
    }
}

impl NativePlugin for Sleeper {
    fn manifest(&self) -> &'static str {
        "id = \"test:late\"\nversion = \"1.0.0\"\n\
         [permissions]\nrequest = [\"host:blocks/behaviour\"]\n\
         [blocks]\n\"minecraft:wheat\" = [\"use\"]\n\"minecraft:furnace\" = [\"smelt\"]\n"
    }

    fn start(self: Box<Self>, _: &NativeContext) -> Result<Box<dyn PluginInstance>, String> {
        Ok(self)
    }
}

impl PluginInstance for Sleeper {
    fn tick(&mut self, _: TickInput) -> Result<TickOutput, PluginFault> {
        Ok(TickOutput::default())
    }

    fn claimed(&mut self) -> Option<&mut dyn ClaimedBlocks> {
        Some(self)
    }

    fn take_traps(&mut self) -> u32 {
        0
    }

    fn report_traps(&mut self, _: &TrapSignal) {}
}

impl ClaimedBlocks for Sleeper {
    fn block_hook(&mut self, _: &Lent, _: BlockHook, _: u64, _: &[u64]) -> Result<(), PluginFault> {
        Ok(())
    }

    fn block_steps(
        &mut self,
        _: &Lent,
        _: BlockHook,
        _: u64,
        _: &[Footstep],
    ) -> Result<(), PluginFault> {
        Ok(())
    }

    fn minecart_ticks(
        &mut self,
        _: &Lent,
        _: u64,
        _: &[ClaimedCart],
    ) -> Result<Vec<CartState>, PluginFault> {
        Ok(Vec::new())
    }

    fn weather_ticks(&mut self, _: &Lent, _: u64, _: &[WeatherColumn]) -> Result<(), PluginFault> {
        Ok(())
    }

    fn block_douses(&mut self, _: &Lent, _: u64, _: &[Doused]) -> Result<(), PluginFault> {
        Ok(())
    }

    fn block_build(
        &mut self,
        _: &Lent,
        _: u64,
        _: u64,
        _: u32,
        _: Option<Handle>,
    ) -> Result<bool, PluginFault> {
        Ok(false)
    }

    fn block_strike(&mut self, _: &Lent, _: u64, _: &Strike) -> Result<StrikeOutcome, PluginFault> {
        Ok(StrikeOutcome::Nothing)
    }

    fn grow(&mut self, _: &Lent, _: BlockHook, _: u64, _: u64) -> Result<bool, PluginFault> {
        Ok(false)
    }

    fn block_use(
        &mut self,
        level: &Lent,
        _: u64,
        at: u64,
        _: Handle,
        _: ClickAt,
        _: &str,
    ) -> Result<Option<Held>, PluginFault> {
        self.sleep_and_set(level, at);
        Ok(Some(Held::Keep))
    }

    fn block_compost(&mut self, _: &Lent, _: u64, _: u64, _: &str) -> Result<bool, PluginFault> {
        Ok(false)
    }

    fn block_dispense(
        &mut self,
        _: &Lent,
        _: u64,
        _: u64,
        _: u8,
        _: &str,
    ) -> Result<Option<DispenseAnswer>, PluginFault> {
        Ok(None)
    }

    fn hold_use(&mut self, _: &Lent, _: u64, _: &HeldCall) -> Result<u32, PluginFault> {
        Ok(0)
    }

    fn held_steps(&mut self, _: &Lent, _: u64, _: &[HeldCall]) -> Result<Vec<u32>, PluginFault> {
        Ok(Vec::new())
    }

    fn held_ends(&mut self, _: &Lent, _: u64, _: &[HeldCall]) -> Result<(), PluginFault> {
        Ok(())
    }

    fn station(
        &mut self,
        level: &Lent,
        _: u64,
        at: u64,
        _: &Question,
    ) -> Result<Answer, PluginFault> {
        self.sleep_and_set(level, at);
        Ok(Answer::Smelted(None))
    }
}

/// Waits for the `n`th call to wake and checks that its set was refused.
async fn woke(refused: &Refused, n: usize) {
    for _ in 0..600 {
        if refused.lock().unwrap().len() >= n {
            break;
        }
        clock::sleep(Duration::from_millis(100)).await;
    }
    assert_eq!(refused.lock().unwrap().get(n - 1), Some(&true));
}

#[tokio::test]
async fn a_use_and_a_furnace_question_past_the_deadline_give_the_world_back() {
    logs::capture();
    let refused = Refused::default();
    let field = Field {
        stone: Flat {
            bedrock: state("bedrock").unwrap(),
            stone: state("stone").unwrap(),
            glowstone: 0,
        },
    };
    let dir = scene::add(stage(&[]).approve("test:late", &["host:blocks/behaviour"]));
    let providers = WorldProviders::default().generator("test:flat", Arc::new(field));
    let config = config(&dir, &extra(0));
    let natives: Vec<Box<dyn NativePlugin>> = vec![Box::new(Sleeper(Arc::clone(&refused)))];
    let instance = Instance::start_full(&config, natives, None, &providers)
        .await
        .expect("instance starts");
    let mut ann = Player::new(joined(&instance, "Ann").await);

    ann.use_on(WHEAT[0]).await;
    // The world is there while the handler still sleeps.
    scene::block(&instance, [5, 64, 0], "stone");
    sees(&mut ann.client, [5, 64, 0], "stone").await;
    woke(&refused, 1).await;
    assert_eq!(
        ann.client.block_at(WHEAT[0][0], WHEAT[0][1], WHEAT[0][2]),
        state_of("wheat")
    );

    let furnace = "furnace{Items:[{Slot:0b,id:\"minecraft:cobblestone\",count:1},\
                   {Slot:1b,id:\"minecraft:coal\",count:1}]}";
    scene::block(&instance, [1, 63, 0], furnace);
    scene::block(&instance, [5, 65, 0], "stone");
    sees(&mut ann.client, [5, 65, 0], "stone").await;
    woke(&refused, 2).await;
    assert!(instance.kernel_stats().pauses().is_empty());
    instance.shutdown().await;
}
