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
import net.minecraft.world.level.EmptyBlockGetter;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.block.state.BlockState;
import net.minecraft.world.phys.AABB;

/**
 * Writes the collision boxes of every block state, and what each block does to who moves on it,
 * for `vanilla:physics`. Run by
 * `cargo xtask extract-data`; the output is not committed.
 *
 * <p>The shapes are those of an empty world at the origin with no entity, so blocks whose shape
 * depends on the neighbours' block entities, on the entity or on the position (bamboo's offset)
 * give their default shape.
 */
public final class CollisionReport {
    public static void main(String[] args) throws IOException {
        SharedConstants.tryDetectVersion();
        Bootstrap.bootStrap();
        Bootstrap.validate();
        Map<String, Integer> ids = new LinkedHashMap<>();
        List<String> shapes = new ArrayList<>();
        StringBuilder states = new StringBuilder();
        int count = Block.BLOCK_STATE_REGISTRY.size();
        for (int id = 0; id < count; id++) {
            BlockState s = Block.BLOCK_STATE_REGISTRY.byId(id);
            if (s == null) {
                throw new IllegalStateException("gap in state ids at " + id);
            }
            StringBuilder boxes = new StringBuilder("[");
            for (AABB b : s.getCollisionShape(EmptyBlockGetter.INSTANCE, BlockPos.ZERO).toAabbs()) {
                if (boxes.length() > 1) {
                    boxes.append(',');
                }
                boxes.append('[').append(b.minX).append(',').append(b.minY).append(',')
                    .append(b.minZ).append(',').append(b.maxX).append(',').append(b.maxY)
                    .append(',').append(b.maxZ).append(']');
            }
            String shape = boxes.append(']').toString();
            Integer known = ids.get(shape);
            if (known == null) {
                known = shapes.size();
                ids.put(shape, known);
                shapes.add(shape);
            }
            if (id > 0) {
                states.append(',');
            }
            states.append(known);
        }
        Files.writeString(Path.of(args[0]), "{\n\"shapes\":[\n" + String.join(",\n", shapes)
            + "\n],\n\"states\":[" + states + "],\n\"factors\":{\n" + factors() + "\n}\n}\n");
    }

    /** Friction, speed, jump and bounce of each block where they are not the usual ones. */
    private static String factors() {
        List<String> out = new ArrayList<>();
        for (Block block : BuiltInRegistries.BLOCK) {
            float[] f = {
                block.getFriction(), block.getSpeedFactor(), block.getJumpFactor(), block.getBounceRestitution()
            };
            if (f[0] != 0.6F || f[1] != 1.0F || f[2] != 1.0F || f[3] != 0.0F) {
                out.add("\"" + BuiltInRegistries.BLOCK.getKey(block) + "\":[" + f[0] + "," + f[1] + "," + f[2]
                    + "," + f[3] + "]");
            }
        }
        return String.join(",\n", out);
    }
}
