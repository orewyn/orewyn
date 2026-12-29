import it.unimi.dsi.fastutil.objects.Object2IntMap;
import java.io.IOException;
import java.lang.reflect.Field;
import java.lang.reflect.InvocationHandler;
import java.lang.reflect.Proxy;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.TreeMap;
import net.minecraft.SharedConstants;
import net.minecraft.core.BlockPos;
import net.minecraft.core.Direction;
import net.minecraft.core.HolderLookup;
import net.minecraft.core.RegistryAccess;
import net.minecraft.core.component.DataComponentInitializers;
import net.minecraft.core.component.DataComponents;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.data.registries.VanillaRegistries;
import net.minecraft.server.Bootstrap;
import net.minecraft.sounds.SoundEvent;
import net.minecraft.sounds.SoundEvents;
import net.minecraft.world.item.BlockItem;
import net.minecraft.world.item.Item;
import net.minecraft.world.item.ItemStack;
import net.minecraft.world.item.component.BlockItemStateProperties;
import net.minecraft.world.level.EmptyBlockGetter;
import net.minecraft.world.level.LevelReader;
import net.minecraft.world.level.block.BarrelBlock;
import net.minecraft.world.level.block.BasePressurePlateBlock;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.block.Blocks;
import net.minecraft.world.level.block.ButtonBlock;
import net.minecraft.world.level.block.ChestBlock;
import net.minecraft.world.level.block.DoorBlock;
import net.minecraft.world.level.block.EnderChestBlock;
import net.minecraft.world.level.block.FenceGateBlock;
import net.minecraft.world.level.block.FireBlock;
import net.minecraft.world.level.block.LeverBlock;
import net.minecraft.world.level.block.piston.PistonBaseBlock;
import net.minecraft.world.level.block.ShulkerBoxBlock;
import net.minecraft.world.level.block.TrapDoorBlock;
import net.minecraft.world.level.block.sounds.BlockSoundSet;
import net.minecraft.world.level.block.state.BlockState;
import net.minecraft.world.level.block.state.properties.NoteBlockInstrument;
import net.minecraft.world.level.block.state.properties.BlockSetType;
import net.minecraft.world.level.block.state.properties.WoodType;
import net.minecraft.world.level.material.FluidState;

/**
 * Writes what placing and breaking blocks needs and the other reports lack: for each block state
 * its hardness, whether drops need the correct tool and whether lava lights it, the odds with
 * which fire catches and burns each block, and for each item that places blocks the
 * blocks it places, and for each block the item that the pick key gives. Run by
 * `cargo xtask extract-data`; the output is not committed.
 *
 * <p>Sound IDs are those of the sound event registry; a place sound of -1 is none.
 *
 * <p>Output: {@code {"states": [[hardness, requiresTool, ignitedByLava, placeSound, volume,
 * pitch, pushReaction, hasBlockEntity, blastResistance, mapColor, fluidTopMapColor], ...], "toggles": {...}, "use": {...},
 * "flammable": {"minecraft:oak_planks": [igniteOdds, burnOdds], ...},
 * "items": {"minecraft:torch": ["minecraft:torch", "minecraft:wall_torch"], ...}}}. The first
 * block of an item is the one that it stands on; a second one is its wall form.
 *
 * <p>{@code "picks": {"minecraft:wheat": ["minecraft:wheat_seeds"],
 * "minecraft:beehive": ["minecraft:beehive", "honey_level=0"], ...}} is, for each block, the
 * item, then the properties of its state that the item keeps, each with a plain item's value. A block that gives no item has no row.
 */
public final class BehaviourReport {
    public static void main(String[] args) throws IOException, ReflectiveOperationException {
        SharedConstants.tryDetectVersion();
        Bootstrap.bootStrap();
        Bootstrap.validate();
        HolderLookup.Provider registries = VanillaRegistries.createWorldLookup();
        StringBuilder out = new StringBuilder("{\"states\":[");
        int count = Block.BLOCK_STATE_REGISTRY.size();
        for (int id = 0; id < count; id++) {
            BlockState s = Block.BLOCK_STATE_REGISTRY.byId(id);
            out.append(id > 0 ? "," : "")
                .append('[').append(s.getDestroySpeed(EmptyBlockGetter.INSTANCE, BlockPos.ZERO))
                .append(',').append(s.requiresCorrectToolForDrops() ? 1 : 0)
                .append(',').append(s.ignitedByLava() ? 1 : 0);
            BlockSoundSet set = s.getSounds()
                .map(key -> registries.lookupOrThrow(key.registryKey()).getOrThrow(key).value())
                .map(BlockSoundSet.class::cast)
                .orElse(BlockSoundSet.EMPTY);
            out.append(',').append(set.placeSound().map(h -> sound(h.value())).orElse(-1))
                .append(',').append(set.volume())
                .append(',').append(set.pitch())
                .append(",\"").append(s.getPistonPushReaction().name().toLowerCase(Locale.ROOT))
                .append("\",").append(s.hasBlockEntity() ? 1 : 0)
                .append(',').append(blastResistance(s))
                .append(',').append(mapColor(s))
                .append(',').append(mapColor(surface(s))).append(']');
        }
        out.append("],\"flammable\":{").append(flammable()).append("},\"toggles\":{")
            .append(toggles()).append("},\"use\":{")
            .append("\"minecraft:flint_and_steel\":").append(sound(SoundEvents.FLINTANDSTEEL_USE))
            .append(",\"tnt_primed\":").append(sound(SoundEvents.TNT_PRIMED))
            .append(",\"explode\":").append(sound(SoundEvents.GENERIC_EXPLODE.value()))
            .append(",\"minecraft:fire_charge\":").append(sound(SoundEvents.FIRECHARGE_USE))
            .append(named("item.bucket.fill", SoundEvents.BUCKET_FILL))
            .append(named("item.bucket.fill_lava", SoundEvents.BUCKET_FILL_LAVA))
            .append(named("item.bucket.fill_powder_snow", SoundEvents.BUCKET_FILL_POWDER_SNOW))
            .append(named("item.bucket.empty", SoundEvents.BUCKET_EMPTY))
            .append(named("item.bucket.empty_lava", SoundEvents.BUCKET_EMPTY_LAVA))
            .append(named("item.bucket.empty_powder_snow", SoundEvents.BUCKET_EMPTY_POWDER_SNOW.value()))
            .append(named("item.bottle.fill", SoundEvents.BOTTLE_FILL))
            .append(named("item.bottle.empty", SoundEvents.BOTTLE_EMPTY))
            .append(named("block.composter.empty", SoundEvents.COMPOSTER_EMPTY))
            .append(named("block.composter.ready", SoundEvents.COMPOSTER_READY))
            .append(named("block.cake.add_candle", SoundEvents.CAKE_ADD_CANDLE))
            .append(named("block.pumpkin.carve", SoundEvents.PUMPKIN_CARVE))
            .append(named("block.fire.extinguish", SoundEvents.FIRE_EXTINGUISH))
            .append(named("block.amethyst_block.chime", SoundEvents.AMETHYST_BLOCK_CHIME))
            .append(signalSounds())
            .append(named("item.honeycomb.wax_on", SoundEvents.HONEYCOMB_WAX_ON.value()))
            .append(named("item.axe.strip", SoundEvents.AXE_STRIP.value()))
            .append(named("item.axe.scrape", SoundEvents.AXE_SCRAPE.value()))
            .append(named("item.axe.wax_off", SoundEvents.AXE_WAX_OFF.value()))
            .append(named("item.hoe.till", SoundEvents.HOE_TILL.value()))
            .append(named("item.shovel.flatten", SoundEvents.SHOVEL_FLATTEN.value()))
            .append(named("block.respawn_anchor.charge", SoundEvents.RESPAWN_ANCHOR_CHARGE))
            .append(named("block.tripwire.attach", SoundEvents.TRIPWIRE_ATTACH))
            .append(named("block.tripwire.detach", SoundEvents.TRIPWIRE_DETACH))
            .append(named("block.tripwire.click_on", SoundEvents.TRIPWIRE_CLICK_ON))
            .append(named("block.tripwire.click_off", SoundEvents.TRIPWIRE_CLICK_OFF))
            .append(named("ui.loom.take_result", SoundEvents.UI_LOOM_TAKE_RESULT))
            .append(named("item.dye.use", SoundEvents.DYE_USE))
            .append(named("item.glow_ink_sac.use", SoundEvents.GLOW_INK_SAC_USE))
            .append(named("item.ink_sac.use", SoundEvents.INK_SAC_USE))
            .append(named("block.sign.waxed_interact_fail", SoundEvents.WAXED_SIGN_INTERACT_FAIL))
            .append(named("block.hanging_sign.waxed_interact_fail", SoundEvents.WAXED_HANGING_SIGN_INTERACT_FAIL))
            .append("},\"items\":{");
        boolean first = true;
        for (Item item : BuiltInRegistries.ITEM) {
            if (!(item instanceof BlockItem blockItem)) {
                continue;
            }
            Map<Block, Item> placed = new LinkedHashMap<>();
            blockItem.registerBlocks(placed, item);
            List<String> names = new ArrayList<>();
            names.add(name(blockItem.getBlock()));
            for (Block block : placed.keySet()) {
                if (block != blockItem.getBlock()) {
                    names.add(name(block));
                }
            }
            out.append(first ? "" : ",").append('"').append(BuiltInRegistries.ITEM.getKey(item))
                .append("\":[").append(String.join(",", names)).append(']');
            first = false;
        }
        out.append("},\"picks\":{").append(picks());
        Files.writeString(Path.of(args[0]), out.append("}}\n"));
    }

    /** What vanilla's `getCloneItemStack` gives without block entity data. */
    private static int mapColor(BlockState s) {
        return s.getMapColor(EmptyBlockGetter.INSTANCE, BlockPos.ZERO).id;
    }

    /**
     * The state that a map colours a column of fluid by, where {@code s} is its top: the
     * fluid's own block when the state holds a fluid and its up face is not sturdy.
     */
    private static BlockState surface(BlockState s) {
        FluidState fluid = s.getFluidState();
        boolean own = fluid.isEmpty()
                || s.isFaceSturdy(EmptyBlockGetter.INSTANCE, BlockPos.ZERO, Direction.UP);
        return own ? s : fluid.createLegacyBlock();
    }

    private static String picks() {
        // An item stack needs the default components of its item.
        BuiltInRegistries.DATA_COMPONENT_INITIALIZERS
            .build(VanillaRegistries.createWorldLookup())
            .forEach(DataComponentInitializers.PendingComponents::apply);
        LevelReader empty = emptyLevel();
        List<String> rows = new ArrayList<>();
        for (Block block : BuiltInRegistries.BLOCK) {
            BlockState state = block.defaultBlockState();
            ItemStack stack = state.getCloneItemStack(empty, BlockPos.ZERO, false);
            if (stack.isEmpty()) {
                continue;
            }
            List<String> row = new ArrayList<>();
            row.add("\"" + BuiltInRegistries.ITEM.getKey(stack.getItem()) + "\"");
            BlockItemStateProperties kept = stack.get(DataComponents.BLOCK_STATE);
            if (kept != null) {
                // With the value of a plain item, which a stack does not keep as a change.
                new TreeMap<>(kept.properties())
                    .forEach((p, value) -> row.add("\"" + p + "=" + value + "\""));
            }
            rows.add(name(block) + ":[" + String.join(",", row) + "]");
        }
        return String.join(",", rows);
    }

    /** A level without block entities: all that a clone item asks for beside the registries. */
    private static LevelReader emptyLevel() {
        InvocationHandler handler = (proxy, method, args) -> {
            // A stem looks its seeds up in the registries.
            if (method.getName().equals("registryAccess")) {
                return RegistryAccess.fromRegistryOfRegistries(BuiltInRegistries.REGISTRY);
            }
            if (method.isDefault()) {
                return InvocationHandler.invokeDefault(proxy, method, args);
            }
            return null;
        };
        return (LevelReader) Proxy.newProxyInstance(
            LevelReader.class.getClassLoader(), new Class<?>[] {LevelReader.class}, handler);
    }

    private static int sound(SoundEvent event) {
        return BuiltInRegistries.SOUND_EVENT.getId(event);
    }

    private static String named(String key, SoundEvent event) {
        return ",\"" + key + "\":" + sound(event);
    }

    /** The sounds of shelves, chiseled bookshelves and decorated pots. */
    private static String displaySounds() {
        return named("block.shelf.activate", SoundEvents.SHELF_ACTIVATE)
            + named("block.shelf.deactivate", SoundEvents.SHELF_DEACTIVATE)
            + named("block.shelf.place_item", SoundEvents.SHELF_PLACE_ITEM)
            + named("block.shelf.take_item", SoundEvents.SHELF_TAKE_ITEM)
            + named("block.shelf.single_swap", SoundEvents.SHELF_SINGLE_SWAP)
            + named("block.shelf.multi_swap", SoundEvents.SHELF_MULTI_SWAP)
            + named("block.chiseled_bookshelf.insert", SoundEvents.CHISELED_BOOKSHELF_INSERT)
            + named("block.chiseled_bookshelf.insert.enchanted", SoundEvents.CHISELED_BOOKSHELF_INSERT_ENCHANTED)
            + named("block.chiseled_bookshelf.pickup", SoundEvents.CHISELED_BOOKSHELF_PICKUP)
            + named("block.chiseled_bookshelf.pickup.enchanted", SoundEvents.CHISELED_BOOKSHELF_PICKUP_ENCHANTED)
            + named("block.decorated_pot.insert", SoundEvents.DECORATED_POT_INSERT)
            + named("block.decorated_pot.insert_fail", SoundEvents.DECORATED_POT_INSERT_FAIL)
            + named("block.beehive.shear", SoundEvents.BEEHIVE_SHEAR)
            + named("entity.copper_golem.become_statue", SoundEvents.COPPER_GOLEM_BECOME_STATUE)
            + named("block.dried_ghast.transition", SoundEvents.DRIED_GHAST_TRANSITION)
            + named("entity.ghastling.spawn", SoundEvents.GHASTLING_SPAWN)
            + named("block.eyeblossom.open", SoundEvents.EYEBLOSSOM_OPEN)
            + named("block.eyeblossom.open_long", SoundEvents.EYEBLOSSOM_OPEN_LONG)
            + named("block.eyeblossom.close", SoundEvents.EYEBLOSSOM_CLOSE)
            + named("block.eyeblossom.close_long", SoundEvents.EYEBLOSSOM_CLOSE_LONG);
    }

    /** The sounds of note blocks by instrument, of bells and of copper bulbs, and the block IDs
     * that the block events of note blocks and bells name. */
    private static String signalSounds() {
        StringBuilder out = new StringBuilder();
        for (NoteBlockInstrument instrument : NoteBlockInstrument.values()) {
            // A custom head plays the sound of its skull, which has none of its own.
            if (!instrument.hasCustomSound()) {
                out.append(named("note." + instrument.ordinal(), instrument.getSoundEvent().value()));
            }
        }
        return out.append(named("block.bell.use", SoundEvents.BELL_BLOCK))
            .append(named("block.copper_bulb.turn_on", SoundEvents.COPPER_BULB_TURN_ON))
            .append(named("block.copper_bulb.turn_off", SoundEvents.COPPER_BULB_TURN_OFF))
            .append(named("block.big_dripleaf.tilt_down", SoundEvents.BIG_DRIPLEAF_TILT_DOWN))
            .append(named("block.big_dripleaf.tilt_up", SoundEvents.BIG_DRIPLEAF_TILT_UP))
            .append(displaySounds())
            .append(",\"id.note_block\":").append(BuiltInRegistries.BLOCK.getId(Blocks.NOTE_BLOCK))
            .append(",\"id.bell\":").append(BuiltInRegistries.BLOCK.getId(Blocks.BELL))
            .toString();
    }

    /**
     * The blocks that sound when they open and close, or switch on and off:
     * {@code "name": [open, close, blockId]}.
     */
    private static String toggles() throws ReflectiveOperationException {
        List<String> rows = new ArrayList<>();
        for (Block block : BuiltInRegistries.BLOCK) {
            SoundEvent open = null;
            SoundEvent close = null;
            if (block instanceof DoorBlock door) {
                open = door.type().doorOpen();
                close = door.type().doorClose();
            } else if (block instanceof TrapDoorBlock) {
                BlockSetType type = (BlockSetType) field(TrapDoorBlock.class, "type", block);
                open = type.trapdoorOpen();
                close = type.trapdoorClose();
            } else if (block instanceof FenceGateBlock) {
                WoodType type = (WoodType) field(FenceGateBlock.class, "type", block);
                open = type.fenceGateOpen();
                close = type.fenceGateClose();
            } else if (block instanceof ButtonBlock) {
                BlockSetType type = (BlockSetType) field(ButtonBlock.class, "type", block);
                open = type.buttonClickOn();
                close = type.buttonClickOff();
            } else if (block instanceof PistonBaseBlock) {
                open = SoundEvents.PISTON_EXTEND;
                close = SoundEvents.PISTON_CONTRACT;
            } else if (block == Blocks.POTENT_SULFUR) {
                open = SoundEvents.GEYSER_ERUPTION_START;
                close = SoundEvents.GEYSER_CONTINUOUS_START;
            } else if (block instanceof LeverBlock) {
                open = SoundEvents.LEVER_CLICK;
                close = SoundEvents.LEVER_CLICK;
            } else if (block instanceof ChestBlock chest) {
                open = chest.getOpenChestSound();
                close = chest.getCloseChestSound();
            } else if (block instanceof EnderChestBlock) {
                open = SoundEvents.ENDER_CHEST_OPEN;
                close = SoundEvents.ENDER_CHEST_CLOSE;
            } else if (block instanceof ShulkerBoxBlock) {
                open = SoundEvents.SHULKER_BOX_OPEN;
                close = SoundEvents.SHULKER_BOX_CLOSE;
            } else if (block instanceof BarrelBlock) {
                open = SoundEvents.BARREL_OPEN;
                close = SoundEvents.BARREL_CLOSE;
            }
            if (block instanceof BasePressurePlateBlock) {
                BlockSetType type = (BlockSetType) field(BasePressurePlateBlock.class, "type", block);
                open = type.pressurePlateClickOn();
                close = type.pressurePlateClickOff();
            }
            if (open != null) {
                rows.add(name(block) + ":[" + sound(open) + "," + sound(close) + ","
                    + BuiltInRegistries.BLOCK.getId(block) + "]");
            }
        }
        return String.join(",", rows);
    }

    private static Object field(Class<?> of, String name, Object on)
            throws ReflectiveOperationException {
        Field f = of.getDeclaredField(name);
        f.setAccessible(true);
        return f.get(on);
    }

    /** What a state takes from an explosion's ray; -1 for air. */
    private static float blastResistance(BlockState s) {
        if (s.isAir() && s.getFluidState().isEmpty()) {
            return -1.0F;
        }
        return Math.max(s.getBlock().getExplosionResistance(),
            s.getFluidState().getExplosionResistance());
    }

    /** The odds of `FireBlock` for each block that has any: `"name": [ignite, burn]`. */
    @SuppressWarnings("unchecked")
    private static String flammable() throws ReflectiveOperationException {
        Object2IntMap<Block> ignite = odds("igniteOdds");
        Object2IntMap<Block> burn = odds("burnOdds");
        List<String> rows = new ArrayList<>();
        for (Block block : BuiltInRegistries.BLOCK) {
            if (ignite.containsKey(block) || burn.containsKey(block)) {
                rows.add(name(block) + ":[" + ignite.getInt(block) + "," + burn.getInt(block) + "]");
            }
        }
        return String.join(",", rows);
    }

    @SuppressWarnings("unchecked")
    private static Object2IntMap<Block> odds(String field) throws ReflectiveOperationException {
        Field f = FireBlock.class.getDeclaredField(field);
        f.setAccessible(true);
        return (Object2IntMap<Block>) f.get(Blocks.FIRE);
    }

    private static String name(Block block) {
        return "\"" + BuiltInRegistries.BLOCK.getKey(block) + "\"";
    }
}
