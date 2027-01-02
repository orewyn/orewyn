//! One import for plugin code: `use orewyn::prelude::*;`.
//!
//! ```
//! use orewyn::prelude::*;
//!
//! let spoken: String = format!("{}", BlockPos::new(1, 64, -3).x);
//! assert_eq!(spoken, "1");
//! ```

pub use alloc::borrow::ToOwned;
pub use alloc::boxed::Box;
pub use alloc::format;
pub use alloc::string::{String, ToString};
pub use alloc::vec;
pub use alloc::vec::Vec;

pub use crate::advancements::ListedAdvancement;
#[cfg(orewyn_worlds)]
pub use crate::blocks::Explosion;
pub use crate::blocks::{BiomeId, BlockState, BoxMove, HeightKind};
pub use crate::clients::{Abilities, ClientInfo, GameMode, HeldKeys, Ride, Stance};
pub use crate::cmd::Command;
pub use crate::commands::Level;
pub use crate::components::{Row, Rows};
#[cfg(orewyn_worlds)]
pub use crate::data::Data;
pub use crate::data::DataValue;
pub use crate::dialogs::{AfterAction, Dialog, DialogButton, DialogInput};
pub use crate::display::{BarColor, Sound, SoundCategory, TabEntry, Team, Weather};
#[cfg(orewyn_worlds)]
pub use crate::entities::EntityState;
#[cfg(orewyn_worlds)]
pub use crate::entities::SwingAnimation;
pub use crate::events::{
    AdvancementDone, AdvancementLoad, AdvancementRevoke, AdvancementReward, AnswerScreen,
    BlockBurn, BlockDecay, BlockDrop, BlockExplode, BlockFace, BlockFade, BlockFlow, BlockForm,
    BlockGrow, BlockIgnite, BlockPiston, BlockSpread, BlockUpdate, BreakCause, BreakEntity,
    BreakLoss, Cancellable, ClickMode, Decisions, DialogValue, DigStage, DismountReason,
    EntityDamage, EntityDeath, EventEntity, ExperienceCause, FishState, GameModeCause,
    GatewayEntry, GatewayTraveller, Hand, HitTarget, Impact, InteractAction, Killer, Kind,
    LightningCause, LightningStrike, LootLoad, LootMap, Modifier, PackState, PlayerAnswerRefused,
    PlayerAttack, PlayerBreakBlock, PlayerBreakHanging, PlayerBroke, PlayerChat, PlayerCommand,
    PlayerCommandSuggest, PlayerConnection, PlayerConsumeItem, PlayerContainerClick,
    PlayerContainerClose, PlayerContainerCraft, PlayerContainerDrag, PlayerContainerOpen,
    PlayerCrafted, PlayerCreativeText, PlayerCustomClick, PlayerDamage, PlayerDamageItem,
    PlayerDeath, PlayerDialogAnswer, PlayerDied, PlayerDig, PlayerDismount, PlayerDropItem,
    PlayerDropped, PlayerEditBook, PlayerEditSign, PlayerEditStand, PlayerEffectChange,
    PlayerEnchantItem, PlayerExertion, PlayerExperience, PlayerFell, PlayerFish, PlayerGameMode,
    PlayerHeldSlot, PlayerHit, PlayerHurt, PlayerIgnite, PlayerInput, PlayerInteract,
    PlayerInteractEntity, PlayerInteracted, PlayerJoin, PlayerJump, PlayerLeashEntity, PlayerLogin,
    PlayerMenuClick, PlayerMenuClosed, PlayerMenuText, PlayerMenuTrade, PlayerMessageClick,
    PlayerMined, PlayerMount, PlayerMove, PlayerPayload, PlayerPickedUp, PlayerPickupItem,
    PlayerPlaceBlock, PlayerPlaceHanging, PlayerPong, PlayerPortal, PlayerPush, PlayerQuit,
    PlayerRenameItem, PlayerResourcePack, PlayerRespawn, PlayerRespawnPoint, PlayerSetCommand,
    PlayerSettings, PlayerShearEntity, PlayerShoot, PlayerSignAnswer, PlayerSpectateEnd,
    PlayerSpectateStart, PlayerStepOnBlock, PlayerSwapHands, PlayerSwing, PlayerSwitch,
    PlayerTakeLecternBook, PlayerTeleport, PlayerToggleFlight, PlayerToggleGlide,
    PlayerToggleSneak, PlayerToggleSprint, PlayerUnleashEntity, PlayerUseBucket, PlayerUseItem,
    PlayerUseItemOnBlock, PlayerUseOnBlock, PlayerUsed, PlayerUsedRecipe, PlayerVehicleMove,
    PlayerWake, PortalKind, ProjectileHit, Reaction, RecipeLoad, SampleEntry, SpectateEndReason,
    StandAction, StatisticChange, StatusPing, StatusView, Step, TargetEntity, TeleportCause,
    TextKind, TypedText, Value, Verdict, WakeReason, WorldEvent, WorldEventKind, WorldSetting,
};
pub use crate::handles::{PlayerHandle, WorldHandle};
pub use crate::hooks::StateHooks;
pub use crate::inventory::Container;
pub use crate::items::{EquipmentSlot, Item, slot};
#[cfg(orewyn_worlds)]
pub use crate::loot::{LootContext, LootMob};
pub use crate::menus::{Menu, MenuItem, Screen, Station, Trade, TradeMenu};
pub use crate::npcs::{Npc, NpcAnimation};
#[cfg(orewyn_worlds)]
pub use crate::players::{OnlinePlayer, RespawnPoint, StatusEffect, Vitals};
pub use crate::plugin::{Handlers, Plugin};
pub use crate::progress::{Advancement, Frame, StatKind, StatisticAdd};
pub use crate::random::Random;
pub use crate::registry::{BiomeClimate, BlockProperties, ItemProperties, TagRegistry};
pub use crate::resource_packs::ResourcePack;
pub use crate::saved_worlds::SavedWorldOptions;
pub use crate::storage::ExportFormat;
pub use crate::temporary::WorldOptions;
pub use crate::text::{Span, Text};
pub use crate::world_settings::{BorderHarm, Difficulty, WorldBorder, WorldClock};
pub use crate::{Answer, BlockPos, ChunkPos, Ctx, Error, Query, Rotation, Ticket, Vec3, text};
