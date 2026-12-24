import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import net.minecraft.SharedConstants;
import net.minecraft.core.Direction;
import net.minecraft.server.Bootstrap;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.block.Blocks;
import net.minecraft.world.level.block.state.BlockState;
import net.minecraft.world.phys.AABB;
import net.minecraft.world.phys.shapes.VoxelShape;

/**
 * Writes the light properties of every block state for orewyn's lighting engine:
 * emission, dampening, flags (1: the shape counts, 2: the state is air) and the occlusion shape
 * of each face as a 16 by 16 bit mask. Run by `cargo xtask extract-data`; the output is not committed.
 */
public final class LightReport {
    // Directions in the order of the report: down, up, north, south, west, east.
    private static final Direction[] DIRS = {
        Direction.DOWN, Direction.UP, Direction.NORTH, Direction.SOUTH, Direction.WEST, Direction.EAST
    };

    public static void main(String[] args) throws IOException {
        SharedConstants.tryDetectVersion();
        Bootstrap.bootStrap();
        Bootstrap.validate();
        Map<String, Integer> maskIds = new LinkedHashMap<>();
        List<String> masks = new ArrayList<>();
        maskIds.put(maskOf(null, Direction.DOWN), 0);
        masks.add(maskOf(null, Direction.DOWN));
        int count = Block.BLOCK_STATE_REGISTRY.size();
        StringBuilder states = new StringBuilder();
        int air = -1;
        for (int id = 0; id < count; id++) {
            BlockState s = Block.BLOCK_STATE_REGISTRY.byId(id);
            if (s == null) {
                throw new IllegalStateException("gap in state ids at " + id);
            }
            if (air < 0 && s.is(Blocks.AIR)) {
                air = id;
            }
            boolean shape = s.canOcclude() && s.useShapeForLightOcclusion();
            StringBuilder faces = new StringBuilder();
            for (Direction d : DIRS) {
                String m = shape ? maskOf(s.getFaceOcclusionShape(d), d) : maskOf(null, d);
                Integer mid = maskIds.get(m);
                if (mid == null) {
                    mid = masks.size();
                    maskIds.put(m, mid);
                    masks.add(m);
                }
                faces.append(',').append(mid);
            }
            if (id > 0) {
                states.append(",\n");
            }
            int flags = (shape ? 1 : 0) | (s.isAir() ? 2 : 0);
            states.append('[').append(s.getLightEmission()).append(',').append(s.getLightDampening())
                .append(',').append(flags).append(faces).append(']');
        }
        StringBuilder out = new StringBuilder("{\n\"air\":").append(air).append(",\n\"masks\":[");
        for (int i = 0; i < masks.size(); i++) {
            out.append(i > 0 ? "," : "").append('"').append(masks.get(i)).append('"');
        }
        out.append("],\n\"states\":[\n").append(states).append("\n]}\n");
        Files.writeString(Path.of(args[0]), out);
    }

    /** The face shape as 256 bits (hex, 64 characters): bit `u * 16 + v` for cell (u, v). */
    private static String maskOf(VoxelShape shape, Direction dir) {
        long[] bits = new long[4];
        if (shape != null && !shape.isEmpty()) {
            Direction.Axis axis = dir.getAxis();
            for (AABB box : shape.toAabbs()) {
                double u0 = axis == Direction.Axis.X ? box.minY : box.minX;
                double u1 = axis == Direction.Axis.X ? box.maxY : box.maxX;
                double v0 = axis == Direction.Axis.Z ? box.minY : box.minZ;
                double v1 = axis == Direction.Axis.Z ? box.maxY : box.maxZ;
                int a = cell(u0), b = cell(u1), c = cell(v0), d = cell(v1);
                for (int u = a; u < b; u++) {
                    for (int v = c; v < d; v++) {
                        int n = u * 16 + v;
                        bits[n >> 6] |= 1L << (n & 63);
                    }
                }
            }
        }
        return String.format("%016x%016x%016x%016x", bits[3], bits[2], bits[1], bits[0]);
    }

    private static int cell(double v) {
        double scaled = v * 16.0;
        long rounded = Math.round(scaled);
        if (Math.abs(scaled - rounded) > 1e-6) {
            throw new IllegalStateException("face shape coordinate " + v + " is not a multiple of 1/16");
        }
        return (int) Math.max(0, Math.min(16, rounded));
    }
}
