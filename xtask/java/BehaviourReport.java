import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import net.minecraft.SharedConstants;
import net.minecraft.core.BlockPos;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.server.Bootstrap;
import net.minecraft.world.item.BlockItem;
import net.minecraft.world.item.Item;
import net.minecraft.world.level.EmptyBlockGetter;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.block.state.BlockState;

/**
 * Writes what placing and breaking blocks needs and the other reports lack: for each block state
 * its hardness and whether drops need the correct tool, and for each item that places blocks the
 * blocks it places. Run by `cargo xtask extract-data`; the output is
 * not committed.
 *
 * <p>Output: {@code {"states": [[hardness, requiresTool], ...],
 * "items": {"minecraft:torch": ["minecraft:torch", "minecraft:wall_torch"], ...}}}. The first
 * block of an item is the one that it stands on; a second one is its wall form.
 */
public final class BehaviourReport {
    public static void main(String[] args) throws IOException {
        SharedConstants.tryDetectVersion();
        Bootstrap.bootStrap();
        Bootstrap.validate();
        StringBuilder out = new StringBuilder("{\"states\":[");
        int count = Block.BLOCK_STATE_REGISTRY.size();
        for (int id = 0; id < count; id++) {
            BlockState s = Block.BLOCK_STATE_REGISTRY.byId(id);
            out.append(id > 0 ? "," : "")
                .append('[').append(s.getDestroySpeed(EmptyBlockGetter.INSTANCE, BlockPos.ZERO))
                .append(',').append(s.requiresCorrectToolForDrops() ? 1 : 0).append(']');
        }
        out.append("],\"items\":{");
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

    private static String name(Block block) {
        return "\"" + BuiltInRegistries.BLOCK.getKey(block) + "\"";
    }
}
