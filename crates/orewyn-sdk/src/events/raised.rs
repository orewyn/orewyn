//! The events that the SDK knows, as one type for the dispatcher.

use alloc::{string::String, vec::Vec};

use super::act::{
    PlayerEditBook, PlayerEditSign, PlayerEnchantItem, PlayerExperience, PlayerStepOnBlock,
    PlayerTakeLecternBook,
};
use super::advancement::{AdvancementLoad, AdvancementReward};
use super::block::{
    BlockBurn, BlockDecay, BlockExplode, BlockFade, BlockFlow, BlockForm, BlockGrow, BlockIgnite,
    BlockPiston, BlockSpread,
};
use super::build::{PlayerBreakBlock, PlayerPlaceBlock};
use super::change::{
    PlayerGameMode, PlayerJump, PlayerPush, PlayerSettings, PlayerSwapHands, PlayerTeleport,
    PlayerToggleFlight, PlayerToggleGlide, PlayerToggleSneak, PlayerToggleSprint,
};
use super::chat::PlayerChat;
use super::command::{PlayerCommand, PlayerCommandSuggest};
use super::connection::PlayerConnection;
use super::containers::{
    PlayerContainerClose, PlayerContainerCraft, PlayerContainerDrag, PlayerContainerOpen,
};
use super::dialog::PlayerDialogAnswer;
use super::effect::PlayerEffectChange;
use super::flow::ItemFlow;
use super::hit::{PlayerAttack, PlayerInteractEntity};
use super::interaction::{
    PlayerContainerClick, PlayerDig, PlayerHeldSlot, PlayerPayload, PlayerSwing, PlayerUseItem,
    PlayerUseOnBlock,
};
use super::item::{PlayerConsumeItem, PlayerDamageItem, PlayerDropItem, PlayerPickupItem};
use super::life::{PlayerDeath, PlayerRespawn};
use super::menu::{PlayerMenuClick, PlayerMenuClosed, PlayerMenuText, PlayerMenuTrade};
use super::player::{PlayerJoin, PlayerLogin, PlayerMove, PlayerPong};
use super::portal::PlayerPortal;
use super::progress::{AdvancementDone, AdvancementRevoke, StatisticChange};
use super::resource_pack::PlayerResourcePack;
use super::rest::{PlayerRespawnPoint, PlayerSleep, PlayerWake};
use super::ride::{PlayerDismount, PlayerMount, PlayerVehicleMove};
use super::status::StatusPing;
use super::use_item::{PlayerIgnite, PlayerUseBucket};
use super::{custom_click::PlayerCustomClick, damage::PlayerDamage};

/// An event of one of the types that the SDK knows.
#[derive(Debug, Clone, PartialEq)]
pub enum Raised {
    /// A server list request.
    StatusPing(StatusPing),
    /// A login.
    PlayerLogin(PlayerLogin),
    /// A join.
    PlayerJoin(PlayerJoin),
    /// A movement packet.
    PlayerMove(PlayerMove),
    /// The answer to a ping.
    PlayerPong(PlayerPong),
    /// `orewyn:player/connection`.
    PlayerConnection(PlayerConnection),
    /// `orewyn:player/exertion`.
    PlayerExertion(super::exertion::PlayerExertion),
    /// `orewyn:player/step-on-block`.
    PlayerStepOnBlock(PlayerStepOnBlock),
    /// `orewyn:player/edit-sign`.
    PlayerEditSign(PlayerEditSign),
    /// `orewyn:player/edit-book`.
    PlayerEditBook(PlayerEditBook),
    /// `orewyn:player/take-lectern-book`.
    PlayerTakeLecternBook(PlayerTakeLecternBook),
    /// `orewyn:player/enchant-item`.
    PlayerEnchantItem(PlayerEnchantItem),
    /// `orewyn:player/experience`.
    PlayerExperience(PlayerExperience),
    /// A swing at nothing.
    PlayerSwing(PlayerSwing),
    /// `orewyn:player/attack`.
    PlayerAttack(PlayerAttack),
    /// `orewyn:player/interact-entity`.
    PlayerInteractEntity(PlayerInteractEntity),
    /// `orewyn:player/damage`.
    PlayerDamage(PlayerDamage),
    /// `orewyn:world/entity-damage`.
    EntityDamage(super::mob::EntityDamage),
    /// `orewyn:world/entity-death`.
    EntityDeath(super::mob::EntityDeath),
    /// A step of digging a block.
    PlayerDig(PlayerDig),
    /// The held item used on a block.
    PlayerUseOnBlock(PlayerUseOnBlock),
    /// `orewyn:player/container-click`.
    PlayerContainerClick(PlayerContainerClick),
    /// `orewyn:player/container-open`.
    PlayerContainerOpen(PlayerContainerOpen),
    /// `orewyn:player/container-craft`.
    PlayerContainerCraft(PlayerContainerCraft),
    /// `orewyn:player/container-drag`.
    PlayerContainerDrag(PlayerContainerDrag),
    /// `orewyn:player/container-close`.
    PlayerContainerClose(PlayerContainerClose),
    /// The held item used in the air.
    PlayerUseItem(PlayerUseItem),
    /// Another hotbar slot.
    PlayerHeldSlot(PlayerHeldSlot),
    /// A custom payload.
    PlayerPayload(PlayerPayload),
    /// `orewyn:player/menu-click`.
    PlayerMenuClick(PlayerMenuClick),
    /// `orewyn:player/menu-closed`.
    PlayerMenuClosed(PlayerMenuClosed),
    /// `orewyn:player/menu-trade`.
    PlayerMenuTrade(PlayerMenuTrade),
    /// `orewyn:player/menu-text`.
    PlayerMenuText(PlayerMenuText),
    /// `orewyn:player/dialog-answer`.
    PlayerDialogAnswer(PlayerDialogAnswer),
    /// `orewyn:player/sign-answer`.
    PlayerSignAnswer(super::sign_answer::PlayerSignAnswer),
    /// `orewyn:player/custom-click`.
    PlayerCustomClick(PlayerCustomClick),
    /// `orewyn:player/message-click`.
    PlayerMessageClick(super::message_click::PlayerMessageClick),
    /// `orewyn:player/resource-pack`.
    PlayerResourcePack(PlayerResourcePack),
    /// A chat message.
    PlayerChat(PlayerChat),
    /// A command.
    PlayerCommand(PlayerCommand),
    /// `orewyn:player/command-suggest`.
    PlayerCommandSuggest(PlayerCommandSuggest),
    /// `orewyn:player/death`.
    PlayerDeath(PlayerDeath),
    /// `orewyn:player/respawn`.
    PlayerRespawn(PlayerRespawn),
    /// `orewyn:player/portal`.
    PlayerPortal(PlayerPortal),
    /// `orewyn:player/sleep`.
    PlayerSleep(PlayerSleep),
    /// `orewyn:player/wake`.
    PlayerWake(PlayerWake),
    /// `orewyn:player/respawn-point`.
    PlayerRespawnPoint(PlayerRespawnPoint),
    /// `orewyn:player/drop-item`.
    PlayerDropItem(PlayerDropItem),
    /// `orewyn:player/pickup-item`.
    PlayerPickupItem(PlayerPickupItem),
    /// `orewyn:player/consume-item`.
    PlayerConsumeItem(PlayerConsumeItem),
    /// `orewyn:player/effect-change`.
    PlayerEffectChange(PlayerEffectChange),
    /// `orewyn:player/damage-item`.
    PlayerDamageItem(PlayerDamageItem),
    /// `orewyn:player/break-block`.
    PlayerBreakBlock(PlayerBreakBlock),
    /// `orewyn:player/place-block`.
    PlayerPlaceBlock(PlayerPlaceBlock),
    /// `orewyn:player/mount`.
    PlayerMount(PlayerMount),
    /// `orewyn:player/dismount`.
    PlayerDismount(PlayerDismount),
    /// `orewyn:player/vehicle-move`.
    PlayerVehicleMove(PlayerVehicleMove),
    /// `orewyn:player/toggle-sneak`.
    PlayerToggleSneak(PlayerToggleSneak),
    /// `orewyn:player/toggle-sprint`.
    PlayerToggleSprint(PlayerToggleSprint),
    /// `orewyn:player/toggle-glide`.
    PlayerToggleGlide(PlayerToggleGlide),
    /// `orewyn:player/toggle-flight`.
    PlayerToggleFlight(PlayerToggleFlight),
    /// `orewyn:player/jump`.
    PlayerJump(PlayerJump),
    /// `orewyn:player/settings`.
    PlayerSettings(PlayerSettings),
    /// `orewyn:player/push`.
    PlayerPush(PlayerPush),
    /// `orewyn:player/swap-hands`.
    PlayerSwapHands(PlayerSwapHands),
    /// `orewyn:player/teleport`.
    PlayerTeleport(PlayerTeleport),
    /// `orewyn:player/game-mode`.
    PlayerGameMode(PlayerGameMode),
    /// `orewyn:player/leash-entity`.
    PlayerLeashEntity(super::entity_acts::PlayerLeashEntity),
    /// `orewyn:player/unleash-entity`.
    PlayerUnleashEntity(super::entity_acts::PlayerUnleashEntity),
    /// `orewyn:player/shear-entity`.
    PlayerShearEntity(super::entity_acts::PlayerShearEntity),
    /// `orewyn:player/fish`.
    PlayerFish(super::entity_acts::PlayerFish),
    /// `orewyn:player/shoot`.
    PlayerShoot(super::entity_acts::PlayerShoot),
    /// `orewyn:world/projectile-hit`.
    ProjectileHit(super::entity_acts::ProjectileHit),
    /// `orewyn:player/edit-stand`.
    PlayerEditStand(super::entity_acts::PlayerEditStand),
    /// `orewyn:player/break-hanging`.
    PlayerBreakHanging(super::entity_acts::PlayerBreakHanging),
    /// `orewyn:player/place-hanging`.
    PlayerPlaceHanging(super::entity_acts::PlayerPlaceHanging),
    /// `orewyn:player/use-bucket`.
    PlayerUseBucket(PlayerUseBucket),
    /// `orewyn:player/ignite`.
    PlayerIgnite(PlayerIgnite),
    /// `orewyn:block/flow`.
    BlockFlow(BlockFlow),
    /// `orewyn:block/spread`.
    BlockSpread(BlockSpread),
    /// `orewyn:block/grow`.
    BlockGrow(BlockGrow),
    /// `orewyn:block/explode`.
    BlockExplode(BlockExplode),
    /// `orewyn:block/burn`.
    BlockBurn(BlockBurn),
    /// `orewyn:block/ignite`.
    BlockIgnite(BlockIgnite),
    /// `orewyn:block/fade`.
    BlockFade(BlockFade),
    /// `orewyn:block/form`.
    BlockForm(BlockForm),
    /// `orewyn:block/decay`.
    BlockDecay(BlockDecay),
    /// `orewyn:block/piston`.
    BlockPiston(BlockPiston),
    /// `orewyn:world/gateway`.
    GatewayEntry(super::gateway::GatewayEntry),
    /// `orewyn:world/lightning-strike`.
    LightningStrike(super::lightning::LightningStrike),
    /// `orewyn:loot/load`.
    LootLoad(super::loot::LootLoad),
    /// `orewyn:recipe/load`.
    RecipeLoad(super::recipe::RecipeLoad),
    /// `orewyn:advancement/load`.
    AdvancementLoad(AdvancementLoad),
    /// `orewyn:advancement/reward`.
    AdvancementReward(AdvancementReward),
    /// `orewyn:advancement/done`.
    AdvancementDone(AdvancementDone),
    /// `orewyn:advancement/revoke`.
    AdvancementRevoke(AdvancementRevoke),
    /// `orewyn:world/item-flow`.
    ItemFlow(ItemFlow),
    /// `orewyn:statistic/change`.
    StatisticChange(StatisticChange),
    /// An event that a plugin defines. The payload is that plugin's own bytes.
    Custom {
        /// The event ID.
        event: String,
        /// The payload.
        payload: Vec<u8>,
    },
}
