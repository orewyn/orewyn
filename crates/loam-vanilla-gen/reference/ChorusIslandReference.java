import java.lang.reflect.InvocationHandler;
import java.lang.reflect.Method;
import java.lang.reflect.Proxy;
import java.util.*;
import net.minecraft.core.BlockPos;
import net.minecraft.core.Holder;
import net.minecraft.tags.BlockTags;
import net.minecraft.util.RandomSource;
import net.minecraft.world.level.WorldGenLevel;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.block.Blocks;
import net.minecraft.world.level.block.state.BlockState;
import net.minecraft.world.level.levelgen.WorldgenRandom;
import net.minecraft.world.level.levelgen.XoroshiroRandomSource;
import net.minecraft.world.level.levelgen.feature.*;

/**
 * Runs the vanilla chorus plant, end island and end gateway features on a synthetic level: end stone
 * below a bumpy surface with some taller pillars, air above. Prints every position written, with its
 * final state ID, and the random source's next long.
 */
public class ChorusIslandReference {
    /** The first Y that is air in the column; `chorus_island_tests.rs` has the same function. */
    static int surface(int x, int z) {
        int h = 60 + Math.floorMod(x * 7 + z * 13, 3);
        return Math.floorMod(x * 31 + z * 17, 37) == 0 ? h + 6 : h;
    }

    static final Map<BlockPos, BlockState> written = new TreeMap<>(
        Comparator.<BlockPos>comparingInt(BlockPos::getY).thenComparingInt(BlockPos::getZ)
            .thenComparingInt(BlockPos::getX));

    static BlockState state(BlockPos p) {
        BlockState s = written.get(p);
        if (s != null) return s;
        return (p.getY() < surface(p.getX(), p.getZ()) ? Blocks.END_STONE : Blocks.AIR).defaultBlockState();
    }

    static WorldGenLevel level() {
        InvocationHandler handler = (proxy, method, args) -> {
            switch (method.getName()) {
                case "getBlockState": return state((BlockPos) args[0]);
                case "setBlock": written.put(((BlockPos) args[0]).immutable(), (BlockState) args[1]); return true;
                case "getBlockEntity": return null;
                default:
                    if (method.isDefault()) return InvocationHandler.invokeDefault(proxy, method, args);
                    throw new UnsupportedOperationException(method.toString());
            }
        };
        return (WorldGenLevel) Proxy.newProxyInstance(
            WorldGenLevel.class.getClassLoader(), new Class<?>[]{WorldGenLevel.class}, handler);
    }

    /** The server binds tags when it loads data packs; here only the one the features test. */
    static void bindTags() throws Exception {
        Method bind = Holder.Reference.class.getDeclaredMethod("bindTags", Collection.class);
        bind.setAccessible(true);
        bind.invoke(Blocks.END_STONE.builtInRegistryHolder(), List.of(BlockTags.SUPPORTS_CHORUS_PLANT));
    }

    // The bootstrap wraps System.out in the logger; keep the real one.
    static final java.io.PrintStream out = System.out;

    static void run(String name, Feature feature, long seed, int[][] origins) {
        written.clear();
        RandomSource random = new WorldgenRandom(new XoroshiroRandomSource(seed));
        WorldGenLevel level = level();
        StringBuilder placed = new StringBuilder();
        for (int[] o : origins) {
            int y = o.length == 3 ? o[1] : surface(o[0], o[1]);
            int z = o.length == 3 ? o[2] : o[1];
            placed.append(feature.place(level, null, random, new BlockPos(o[0], y, z)) ? '1' : '0');
        }
        out.println("case " + name + " " + seed + " " + placed + " " + random.nextLong());
        written.forEach((p, s) ->
            out.println(p.getX() + " " + p.getY() + " " + p.getZ() + " " + Block.getId(s)));
    }

    public static void main(String[] a) throws Exception {
        net.minecraft.SharedConstants.tryDetectVersion();
        net.minecraft.server.Bootstrap.bootStrap();
        bindTags();
        // Chorus origins stand on the surface; the last one is in the air and places nothing.
        int[][] plants = {{2, 2}, {9, 9}, {12, 3}, {3, 13}, {7, 7}, {4, 80, 4}};
        for (long seed : new long[]{1L, 42L, -7788990011L, 424242424242L}) {
            run("chorus_plant", new ChorusPlantFeature(), seed, plants);
        }
        for (long seed : new long[]{1L, 42L, -7788990011L, 424242424242L}) {
            run("end_island", new EndIslandFeature(), seed, new int[][]{{8, 70, 8}, {3, 55, 12}});
        }
        run("end_gateway", new EndGatewayFeature(Optional.of(new BlockPos(100, 50, 0)), true), 1L,
            new int[][]{{8, 70, 8}, {2, 61, 2}});
    }
}
