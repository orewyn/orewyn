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
import net.minecraft.world.phys.Vec3;
import net.minecraft.world.phys.shapes.VoxelShape;

/**
 * Writes the collision and outline boxes of every block state, and what each block does to who moves on it,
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
        StringBuilder outlines = new StringBuilder();
        int count = Block.BLOCK_STATE_REGISTRY.size();
        for (int id = 0; id < count; id++) {
            BlockState s = Block.BLOCK_STATE_REGISTRY.byId(id);
            if (s == null) {
                throw new IllegalStateException("gap in state ids at " + id);
            }
            if (id > 0) {
                states.append(',');
                outlines.append(',');
            }
            states.append(index(s.getCollisionShape(EmptyBlockGetter.INSTANCE, BlockPos.ZERO), ids, shapes));
            // Vanilla moves the outline of a plant by a random offset of its position, which is
            // taken off: a ray meets the plant in the middle of its block.
            Vec3 offset = s.getOffset(BlockPos.ZERO);
            VoxelShape outline = s.getShape(EmptyBlockGetter.INSTANCE, BlockPos.ZERO);
            outlines.append(index(outline.move(-offset.x, -offset.y, -offset.z), ids, shapes));
        }
        Files.writeString(Path.of(args[0]), "{\n\"shapes\":[\n" + String.join(",\n", shapes)
            + "\n],\n\"states\":[" + states + "],\n\"outlines\":[" + outlines + "],\n\"factors\":{\n" + factors() + "\n}\n}\n");
    }

    /** Where the boxes of a shape are in `shapes`, which gets them when they are new. */
    private static int index(VoxelShape shape, Map<String, Integer> ids, List<String> shapes) {
        StringBuilder boxes = new StringBuilder("[");
        for (AABB b : shape.toAabbs()) {
            if (boxes.length() > 1) {
                boxes.append(',');
            }
            boxes.append('[').append(b.minX).append(',').append(b.minY).append(',')
                .append(b.minZ).append(',').append(b.maxX).append(',').append(b.maxY)
                .append(',').append(b.maxZ).append(']');
        }
        String text = boxes.append(']').toString();
        return ids.computeIfAbsent(text, key -> {
            shapes.add(key);
            return shapes.size() - 1;
        });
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
