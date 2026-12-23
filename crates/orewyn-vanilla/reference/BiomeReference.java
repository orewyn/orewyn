import net.minecraft.core.registries.Registries;
import net.minecraft.world.level.biome.*;
import net.minecraft.world.level.levelgen.*;
import net.minecraft.world.level.levelgen.densityfunction.*;

/** Prints the overworld biome at quart positions, and for random climate targets, from the vanilla server. */
public class BiomeReference {
    public static void main(String[] a) {
        net.minecraft.SharedConstants.tryDetectVersion();
        net.minecraft.server.Bootstrap.bootStrap();
        var lookup = net.minecraft.data.registries.VanillaRegistries.createWorldLookup();
        var noises = lookup.lookupOrThrow(Registries.NOISE);
        var settings = lookup.lookupOrThrow(Registries.NOISE_SETTINGS).getOrThrow(NoiseGeneratorSettings.OVERWORLD).value();
        var list = lookup.lookupOrThrow(Registries.MULTI_NOISE_BIOME_SOURCE_PARAMETER_LIST)
            .getOrThrow(MultiNoiseBiomeSourceParameterLists.OVERWORLD).value().parameters();
        StringBuilder out = new StringBuilder();
        java.util.Random r = new java.util.Random(5);
        for (int i = 0; i < 3000; i++) {
            float[] v = new float[6];
            for (int k = 0; k < 6; k++) v[k] = (r.nextFloat() * 2.6F - 1.3F);
            var t = Climate.target(v[0], v[1], v[2], v[3], v[4], v[5]);
            out.append("target ").append(t.temperature()).append(' ').append(t.humidity()).append(' ').append(t.continentalness())
               .append(' ').append(t.erosion()).append(' ').append(t.depth()).append(' ').append(t.weirdness()).append(' ')
               .append(list.findValue(t).unwrapKey().get().identifier()).append('\n');
        }
        for (long seed : new long[]{42L, -7L}) {
            RandomState rs = RandomState.createForTesting(noises, seed, settings);
            var sampler = rs.createClimateSampler(SamplerContext.EMPTY_UNCACHED);
            for (int i = 0; i < 400; i++) {
                int qx = i * 13 - 2600 + (i * i) % 29, qy = (i % 25) * 4 - 16, qz = 900 - i * 17 + (i * 5) % 23;
                var t = sampler.sample(qx, qy, qz);
                out.append("quart ").append(seed).append(' ').append(qx).append(' ').append(qy).append(' ').append(qz).append(' ')
                   .append(t.temperature()).append(' ').append(t.humidity()).append(' ').append(t.continentalness()).append(' ')
                   .append(t.erosion()).append(' ').append(t.depth()).append(' ').append(t.weirdness()).append(' ')
                   .append(list.findValue(t).unwrapKey().get().identifier()).append('\n');
            }
        }
        System.out.print(out);
    }
}
