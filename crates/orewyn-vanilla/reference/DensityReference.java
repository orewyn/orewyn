import net.minecraft.core.registries.Registries;
import net.minecraft.world.level.levelgen.*;
import net.minecraft.world.level.levelgen.densityfunction.*;

/** Samples the overworld noise router of the vanilla server at fixed points and prints float bits. */
public class DensityReference {
    public static void main(String[] a) {
        net.minecraft.SharedConstants.tryDetectVersion();
        net.minecraft.server.Bootstrap.bootStrap();
        var lookup = net.minecraft.data.registries.VanillaRegistries.createWorldLookup();
        var noises = lookup.lookupOrThrow(Registries.NOISE);
        var settings = lookup.lookupOrThrow(Registries.NOISE_SETTINGS).getOrThrow(NoiseGeneratorSettings.OVERWORLD).value();
        var r = settings.noiseRouter();
        StringBuilder out = new StringBuilder();
        for (long seed : new long[]{42L, -7L, 123456789012L}) {
            RandomState rs = RandomState.createForTesting(noises, seed, settings);
            Object[][] fns = {{"temperature", r.temperature()}, {"vegetation", r.vegetation()}, {"continents", r.continents()},
                {"erosion", r.erosion()}, {"ridges", r.ridges()}, {"depth", r.depth()}};
            for (Object[] f : fns) {
                out.append(seed).append(' ').append(f[0]);
                for (int i = 0; i < 60; i++) {
                    int x = i * 53 - 1500 + (i * i) % 17, y = i * 7 - 60, z = 2000 - i * 71 + (i * 3) % 11;
                    out.append(' ').append(Float.floatToRawIntBits(rs.sampleBlockValueUncached((DensityFunction) f[1], x, y, z)));
                }
                out.append('\n');
            }
        }
        System.out.print(out);
    }
}
