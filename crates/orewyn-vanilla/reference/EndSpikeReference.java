import java.lang.reflect.Proxy;
import java.util.HashMap;
import java.util.Map;
import net.minecraft.core.BlockPos;
import net.minecraft.world.level.WorldGenLevel;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.block.Blocks;
import net.minecraft.world.level.block.FireBlock;
import net.minecraft.world.level.block.state.BlockState;
import net.minecraft.world.level.levelgen.feature.EndPlatformFeature;
import net.minecraft.world.level.levelgen.feature.EndSpikeFeature;

/** Prints the end spikes of some seeds, and hashes of the blocks of each spike and of the platform. */
public class EndSpikeReference {
    /** Thrown where vanilla goes on to create the end crystal, which needs a whole server level. */
    static final class CrystalReached extends RuntimeException {}

    static final Map<BlockPos, BlockState> blocks = new HashMap<>();

    static BlockState get(BlockPos pos) {
        return blocks.getOrDefault(pos, Blocks.STONE.defaultBlockState());
    }

    static void set(Object pos, Object state) {
        blocks.put(((BlockPos) pos).immutable(), (BlockState) state);
    }

    /** A level over `blocks`, stone where nothing was written. */
    static WorldGenLevel level(long seed) {
        return (WorldGenLevel) Proxy.newProxyInstance(EndSpikeReference.class.getClassLoader(),
            new Class<?>[] {WorldGenLevel.class}, (proxy, method, args) -> switch (method.getName()) {
                case "getSeed" -> seed;
                case "getMinY" -> 0;
                case "getBlockState" -> get((BlockPos) args[0]);
                case "setBlock", "setBlockAndUpdate" -> {
                    set(args[0], args[1]);
                    yield true;
                }
                case "getLevel" -> throw new CrystalReached();
                default -> throw new UnsupportedOperationException(method.getName());
            });
    }

    static long hash(int x0, int x1, int y0, int y1, int z0, int z1) {
        long h = 0;
        for (int x = x0; x <= x1; x++)
            for (int y = y0; y <= y1; y++)
                for (int z = z0; z <= z1; z++)
                    h = h * 31 + Block.getId(get(new BlockPos(x, y, z)));
        return h;
    }

    public static void main(String[] a) throws Exception {
        net.minecraft.SharedConstants.tryDetectVersion();
        net.minecraft.server.Bootstrap.bootStrap();
        var place = EndSpikeFeature.class.getDeclaredMethod("placeSpike",
            net.minecraft.world.level.ServerLevelAccessor.class, net.minecraft.util.RandomSource.class,
            EndSpikeFeature.EndSpike.class);
        place.setAccessible(true);
        var feature = new EndSpikeFeature(java.util.List.of(), false, java.util.Optional.empty());
        for (long seed : new long[] {12345L, -7788990011L, 424242424242L}) {
            WorldGenLevel level = level(seed);
            for (var s : EndSpikeFeature.getSpikesForLevel(level)) {
                int x = s.getCenterX(), z = s.getCenterZ(), r = s.getRadius(), h = s.getHeight();
                blocks.clear();
                try {
                    place.invoke(feature, level, null, s);
                } catch (java.lang.reflect.InvocationTargetException e) {
                    if (!(e.getCause() instanceof CrystalReached)) throw e;
                }
                // What follows the crystal in `placeSpike`.
                BlockPos fire = new BlockPos(x, h + 1, z);
                set(fire.below(), Blocks.BEDROCK.defaultBlockState());
                set(fire, FireBlock.getState(level, fire));
                net.minecraft.server.Bootstrap.realStdoutPrintln("spike " + seed + " " + x + " " + z + " " + r + " " + h + " " + s.isGuarded()
                    + " " + hash(x - r, x + r, 0, h + 10, z - r, z + r));
            }
        }
        blocks.clear();
        EndPlatformFeature.createEndPlatform(level(0), new BlockPos(100, 49, 0), false);
        net.minecraft.server.Bootstrap.realStdoutPrintln("platform " + blocks.size() + " " + hash(98, 102, 48, 51, -2, 2));
    }
}
