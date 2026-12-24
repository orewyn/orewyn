import it.unimi.dsi.fastutil.objects.Object2IntMap;
import java.io.IOException;
import java.lang.reflect.Field;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import net.minecraft.SharedConstants;
import net.minecraft.core.BlockPos;
import net.minecraft.core.HolderLookup;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.data.registries.VanillaRegistries;
import net.minecraft.server.Bootstrap;
import net.minecraft.sounds.SoundEvent;
import net.minecraft.sounds.SoundEvents;
import net.minecraft.world.item.BlockItem;
import net.minecraft.world.item.Item;
import net.minecraft.world.level.EmptyBlockGetter;
import net.minecraft.world.level.block.BarrelBlock;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.block.Blocks;
import net.minecraft.world.level.block.ButtonBlock;
import net.minecraft.world.level.block.ChestBlock;
import net.minecraft.world.level.block.DoorBlock;
import net.minecraft.world.level.block.EnderChestBlock;
import net.minecraft.world.level.block.FenceGateBlock;
import net.minecraft.world.level.block.FireBlock;
import net.minecraft.world.level.block.LeverBlock;
import net.minecraft.world.level.block.ShulkerBoxBlock;
import net.minecraft.world.level.block.TrapDoorBlock;
import net.minecraft.world.level.block.sounds.BlockSoundSet;
import net.minecraft.world.level.block.state.BlockState;
import net.minecraft.world.level.block.state.properties.BlockSetType;
import net.minecraft.world.level.block.state.properties.WoodType;

/**
 * Writes what placing and breaking blocks needs and the other reports lack: for each block state
 * its hardness, whether drops need the correct tool and whether lava lights it, the odds with
 * which fire catches and burns each block, and for each item that places blocks the
 * blocks it places. Run by `cargo xtask extract-data`; the output is
 * not committed.
 *
 * <p>Sound IDs are those of the sound event registry; a place sound of -1 is none.
 *
 * <p>Output: {@code {"states": [[hardness, requiresTool, ignitedByLava, placeSound, volume,
 * pitch], ...], "toggles": {...}, "use": {...},
 * "flammable": {"minecraft:oak_planks": [igniteOdds, burnOdds], ...},
 * "items": {"minecraft:torch": ["minecraft:torch", "minecraft:wall_torch"], ...}}}. The first
 * block of an item is the one that it stands on; a second one is its wall form.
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
                .append(',').append(set.pitch()).append(']');
        }
        out.append("],\"flammable\":{").append(flammable()).append("},\"toggles\":{")
            .append(toggles()).append("},\"use\":{")
            .append("\"minecraft:flint_and_steel\":").append(sound(SoundEvents.FLINTANDSTEEL_USE))
            .append(",\"minecraft:fire_charge\":").append(sound(SoundEvents.FIRECHARGE_USE))
            .append(named("item.bucket.fill", SoundEvents.BUCKET_FILL))
            .append(named("item.bucket.fill_lava", SoundEvents.BUCKET_FILL_LAVA))
            .append(named("item.bucket.fill_powder_snow", SoundEvents.BUCKET_FILL_POWDER_SNOW))
            .append(named("item.bucket.empty", SoundEvents.BUCKET_EMPTY))
            .append(named("item.bucket.empty_lava", SoundEvents.BUCKET_EMPTY_LAVA))
            .append(named("block.fire.extinguish", SoundEvents.FIRE_EXTINGUISH))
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
        Files.writeString(Path.of(args[0]), out.append("}}\n"));
    }

    private static int sound(SoundEvent event) {
        return BuiltInRegistries.SOUND_EVENT.getId(event);
    }

    private static String named(String key, SoundEvent event) {
        return ",\"" + key + "\":" + sound(event);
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
