import net.minecraft.core.registries.Registries;
import net.minecraft.world.level.biome.*;
import net.minecraft.world.level.levelgen.*;

/** Samples the End islands function and the End biome source of the vanilla server. */
public class EndReference {
    public static void main(String[] a) {
        net.minecraft.SharedConstants.tryDetectVersion();
        net.minecraft.server.Bootstrap.bootStrap();
        var lookup = net.minecraft.data.registries.VanillaRegistries.createWorldLookup();
        var noises = lookup.lookupOrThrow(Registries.NOISE);
        var settings = lookup.lookupOrThrow(Registries.NOISE_SETTINGS).getOrThrow(NoiseGeneratorSettings.END).value();
        var source = TheEndBiomeSource.create(lookup.lookupOrThrow(Registries.BIOME));
        StringBuilder out = new StringBuilder();
        for (long seed : new long[]{12345L, -7788990011L, 424242424242L}) {
            RandomState rs = RandomState.createForTesting(noises, seed, settings);
            var climate = rs.createClimateSampler(net.minecraft.world.level.levelgen.densityfunction.SamplerContext.EMPTY_UNCACHED);
            var resolver = source.createResolver(climate);
            out.append(seed).append(" islands");
            for (int i = 0; i < 400; i++) {
                int x = point(i, 0), z = point(i, 1);
                out.append(' ').append(Float.floatToRawIntBits(climate.erosion().sampleValue(x, 0, z)));
            }
            out.append('\n').append(seed).append(" biomes");
            for (int i = 0; i < 2000; i++) {
                var holder = resolver.getNoiseBiome(point(i, 0) >> 2, 16, point(i, 1) >> 2);
                out.append(' ').append(holder.unwrapKey().orElseThrow().identifier().getPath());
            }
            out.append('\n');
        }
        System.out.print(out);
    }

    /** Points near the middle first, then out to about 6,000 blocks. */
    static int point(int i, int axis) {
        int spread = axis == 0 ? 7919 : 4729;
        int range = i % 4 == 0 ? 1500 : 12001;
        return (i * spread + i * i * 31 + axis * 977) % range - range / 2;
    }
}
