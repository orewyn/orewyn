//! The events that the SDK knows, as one type for the dispatcher.

use alloc::{string::String, vec::Vec};

use super::{
    block::BlockBurn, block::BlockDecay, block::BlockExplode, block::BlockFade, block::BlockFlow,
    block::BlockForm, block::BlockGrow, block::BlockIgnite, block::BlockPiston, block::BlockSpread,
    build::PlayerBreakBlock, build::PlayerPlaceBlock, change::PlayerGameMode, change::PlayerJump,
    change::PlayerPush, change::PlayerSettings, change::PlayerSwapHands, change::PlayerTeleport,
    change::PlayerToggleFlight, change::PlayerToggleGlide, change::PlayerToggleSneak,
    change::PlayerToggleSprint, chat::PlayerChat, command::PlayerCommand,
    command::PlayerCommandSuggest, containers::PlayerContainerClose,
    containers::PlayerContainerCraft, containers::PlayerContainerDrag,
    containers::PlayerContainerOpen, custom_click::PlayerCustomClick, damage::PlayerDamage,
    dialog::PlayerDialogAnswer, effect::PlayerEffectChange, flow::ItemFlow, hit::PlayerAttack,
    hit::PlayerInteractEntity, interaction::PlayerContainerClick, interaction::PlayerDig,
    interaction::PlayerHeldSlot, interaction::PlayerPayload, interaction::PlayerSwing,
    interaction::PlayerUseItem, interaction::PlayerUseOnBlock, item::PlayerConsumeItem,
    item::PlayerDamageItem, item::PlayerDropItem, item::PlayerPickupItem, life::PlayerDeath,
    life::PlayerRespawn, player::PlayerJoin, player::PlayerLogin, player::PlayerMove,
    player::PlayerPong, player::PlayerSwitch, progress::AdvancementDone,
    progress::AdvancementRevoke, progress::StatisticChange, resource_pack::PlayerResourcePack,
    ride::PlayerDismount, ride::PlayerMount, ride::PlayerVehicleMove, status::StatusPing,
    use_item::PlayerIgnite, use_item::PlayerUseBucket,
};

/// An event of one of the types that the SDK knows.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum Raised {
    /// What a player did, told after it happened.
    Fact(super::facts::Fact),
    /// A server list request.
    StatusPing(StatusPing),
    /// A login.
    PlayerLogin(PlayerLogin),
    /// A move of a proxy's player.
    PlayerSwitch(PlayerSwitch),
    /// A join.
    PlayerJoin(PlayerJoin),
    /// A movement packet.
    PlayerMove(PlayerMove),
    /// The answer to a ping.
    PlayerPong(PlayerPong),
    /// `orewyn:player/connection`.
    PlayerConnection(super::connection::PlayerConnection),
    /// `orewyn:player/exertion`.
    PlayerExertion(super::exertion::PlayerExertion),
    /// `orewyn:player/step-on-block`.
    PlayerStepOnBlock(super::act::PlayerStepOnBlock),
    /// `orewyn:player/edit-sign`.
    PlayerEditSign(super::act::PlayerEditSign),
    /// `orewyn:player/edit-book`.
    PlayerEditBook(super::act::PlayerEditBook),
    /// `orewyn:player/rename-item`.
    PlayerRenameItem(super::act::PlayerRenameItem),
    /// `orewyn:player/take-lectern-book`.
    PlayerTakeLecternBook(super::act::PlayerTakeLecternBook),
    /// `orewyn:player/enchant-item`.
    PlayerEnchantItem(super::act::PlayerEnchantItem),
    /// `orewyn:player/experience`.
    PlayerExperience(super::act::PlayerExperience),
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
    PlayerMenuClick(super::menu::PlayerMenuClick),
    /// `orewyn:player/menu-closed`.
    PlayerMenuClosed(super::menu::PlayerMenuClosed),
    /// `orewyn:player/menu-trade`.
    PlayerMenuTrade(super::menu::PlayerMenuTrade),
    /// `orewyn:player/menu-text`.
    PlayerMenuText(super::menu::PlayerMenuText),
    /// `orewyn:player/dialog-answer`.
    PlayerDialogAnswer(PlayerDialogAnswer),
    /// `orewyn:player/set-command`.
    PlayerSetCommand(super::set_command::PlayerSetCommand),
    /// `orewyn:player/sign-answer`.
    PlayerSignAnswer(super::answers::PlayerSignAnswer),
    /// `orewyn:player/answer-refused`.
    PlayerAnswerRefused(super::answers::PlayerAnswerRefused),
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
    PlayerPortal(super::portal::PlayerPortal),
    /// `orewyn:player/sleep`.
    PlayerSleep(super::rest::PlayerSleep),
    /// `orewyn:player/wake`.
    PlayerWake(super::rest::PlayerWake),
    /// `orewyn:player/respawn-point`.
    PlayerRespawnPoint(super::rest::PlayerRespawnPoint),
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
    /// `orewyn:world/break-entity`.
    BreakEntity(super::entity_acts::BreakEntity),
    /// `orewyn:player/break-hanging`.
    PlayerBreakHanging(super::entity_acts::PlayerBreakHanging),
    /// `orewyn:player/place-hanging`.
    PlayerPlaceHanging(super::entity_acts::PlayerPlaceHanging),
    /// `orewyn:player/use-bucket`.
    PlayerUseBucket(PlayerUseBucket),
    /// `orewyn:player/ignite`.
    PlayerIgnite(PlayerIgnite),
    /// `orewyn:player/use-item-on-block`.
    PlayerUseItemOnBlock(super::use_item::PlayerUseItemOnBlock),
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
    /// `orewyn:loot/map`.
    LootMap(super::loot::LootMap),
    /// `orewyn:recipe/load`.
    RecipeLoad(super::recipe::RecipeLoad),
    /// `orewyn:advancement/load`.
    AdvancementLoad(super::advancement::AdvancementLoad),
    /// `orewyn:advancement/reward`.
    AdvancementReward(super::advancement::AdvancementReward),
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
