import java.util.BitSet;
import net.minecraft.core.registries.Registries;
import net.minecraft.resources.Identifier;
import net.minecraft.resources.ResourceKey;
import net.minecraft.util.Mth;
import net.minecraft.world.level.ChunkPos;
import net.minecraft.world.level.chunk.CarverOutput;
import net.minecraft.world.level.levelgen.*;
import net.minecraft.world.level.levelgen.carver.WorldCarver;

/** Runs the vanilla carvers over a chunk's 17 by 17 source chunks and prints a hash of what they carve. */
public class CarverReference {
    static final class Out implements CarverOutput {
        final int minY, maxY;
        long hash = 1125899906842597L;
        long calls = 0;
        final BitSet set = new BitSet();
        Out(int minY, int maxY) { this.minY = minY; this.maxY = maxY; }
        public void carve(int x, int y, int z) {
            hash = 31 * hash + (x * 1000003L + z * 4099L + y);
            calls++;
            set.set(((x << 4) + z) * 400 + (y + 64));
        }
        public int minY() { return minY; }
        public int maxY() { return maxY; }
    }

    public static void main(String[] a) {
        net.minecraft.SharedConstants.tryDetectVersion();
        net.minecraft.server.Bootstrap.bootStrap();
        var lookup = net.minecraft.data.registries.VanillaRegistries.createWorldLookup();
        var carvers = lookup.lookupOrThrow(Registries.CARVER);
        StringBuilder out = new StringBuilder();
        long h = 1125899906842597L;
        for (int k = 0; k < 65536; k++) h = 31 * h + Float.floatToRawIntBits(Mth.sin(k / 10430.378350470453));
        out.append("sin ").append(h).append('\n');
        h = 1125899906842597L;
        for (int k = 0; k < 65536; k++) h = 31 * h + Float.floatToRawIntBits(Mth.cos(k / 10430.378350470453));
        out.append("cos ").append(h).append('\n');
        var ctx = new VerticalAnchor.Context(-64, 384, 63);
        String[] names = {"cave", "cave_extra_underground", "canyon", "nether_cave"};
        int[][] chunks = {{0, 0}, {5, -9}, {-33, 17}, {100, 100}, {-2, -2}, {7, 3}};
        for (long seed : new long[]{42L, -7L, 123456789012L}) {
            for (int[] c : chunks) {
                for (int index = 0; index < names.length; index++) {
                    WorldCarver carver = carvers.getOrThrow(ResourceKey.create(Registries.CARVER, Identifier.withDefaultNamespace(names[index]))).value();
                    Out o = new Out(-63, 312);
                    int started = 0;
                    var random = new WorldgenRandom(new LegacyRandomSource(0L));
                    for (int dx = -8; dx <= 8; dx++) for (int dz = -8; dz <= 8; dz++) {
                        ChunkPos src = new ChunkPos(c[0] + dx, c[1] + dz);
                        random.setLargeFeatureSeed(seed + index, src.x(), src.z());
                        if (carver.isStartChunk(random)) {
                            started++;
                            carver.carve(ctx, random, new ChunkPos(c[0], c[1]), src, o);
                        }
                    }
                    out.append(seed).append(' ').append(names[index]).append(' ').append(c[0]).append(' ').append(c[1])
                        .append(' ').append(started).append(' ').append(o.calls).append(' ').append(o.set.cardinality()).append(' ').append(o.hash).append('\n');
                }
            }
        }
        System.out.print(out);
    }
}
