//! A native plugin that claims the placing of sponge and notes the seed and the starts of each
//! call.

use std::sync::{Arc, Mutex};

use orewyn::kernel::{
    Answer, CartState, ClaimedBlocks, ClaimedCart, ClickAt, Doused, Footstep, HeldCall, Lent,
    PluginFault, PluginInstance, Question, Strike, StrikeOutcome, TickInput, TickOutput,
    TrapSignal, WeatherColumn,
};
use orewyn::plugin::BlockHook;
use orewyn::plugin::contracts::Handle;
use orewyn::plugin::host::{NativeContext, NativePlugin};
use orewyn_shared::world::behaviour::{DispenseAnswer, Held};

/// The seed and the starts of each call.
pub type Calls = Arc<Mutex<Vec<(u64, Vec<u64>)>>>;

pub struct Notes(pub Calls);

impl NativePlugin for Notes {
    fn manifest(&self) -> &'static str {
        "id = \"test:notes\"\nversion = \"1.0.0\"\n\
         [permissions]\nrequest = [\"host:blocks/behaviour\"]\n\
         [blocks]\n\"minecraft:sponge\" = [\"placing\"]\n"
    }

    fn start(self: Box<Self>, _: &NativeContext) -> Result<Box<dyn PluginInstance>, String> {
        Ok(self)
    }
}

impl PluginInstance for Notes {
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

impl ClaimedBlocks for Notes {
    fn block_hook(
        &mut self,
        _: &Lent,
        _: BlockHook,
        seed: u64,
        starts: &[u64],
    ) -> Result<(), PluginFault> {
        self.0.lock().unwrap().push((seed, starts.to_vec()));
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
        _: &Lent,
        _: u64,
        _: u64,
        _: Handle,
        _: ClickAt,
        _: &str,
    ) -> Result<Option<Held>, PluginFault> {
        Ok(None)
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

    fn station(&mut self, _: &Lent, _: u64, _: u64, _: &Question) -> Result<Answer, PluginFault> {
        Ok(Answer::Smelted(None))
    }
}
