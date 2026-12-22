import net.minecraft.core.registries.Registries;
import net.minecraft.world.level.levelgen.*;
import net.minecraft.world.level.levelgen.densityfunction.*;

/** Samples final_density and chunk_surface_level of the vanilla server: points and volumes, as float bits. */
public class TerrainReference {
    static void volume(StringBuilder out, RandomState rs, DensityFunction f, String name, long seed, DensityVolume v) {
        DensityBuffer buffer = DensityBuffer.createUnpooled(v.size());
        rs.getSampler(f).sampleVolume(SamplerContext.EMPTY_UNCACHED, buffer, v);
        out.append(seed).append(" volume ").append(name);
        for (int i = 0; i < v.size(); i++) out.append(' ').append(Float.floatToRawIntBits(buffer.get(i)));
        out.append('\n');
    }

    public static void main(String[] a) {
        net.minecraft.SharedConstants.tryDetectVersion();
        net.minecraft.server.Bootstrap.bootStrap();
        var lookup = net.minecraft.data.registries.VanillaRegistries.createWorldLookup();
        var noises = lookup.lookupOrThrow(Registries.NOISE);
        var settings = lookup.lookupOrThrow(Registries.NOISE_SETTINGS).getOrThrow(NoiseGeneratorSettings.OVERWORLD).value();
        var r = settings.noiseRouter();
        StringBuilder out = new StringBuilder();
        for (long seed : new long[]{42L, -7L}) {
            RandomState rs = RandomState.createForTesting(noises, seed, settings);
            Object[][] fns = {{"final_density", r.finalDensity()}, {"chunk_surface_level", r.chunkSurfaceLevel()}};
            for (Object[] f : fns) {
                out.append(seed).append(" point ").append(f[0]);
                for (int i = 0; i < 40; i++) {
                    int x = i * 53 - 1500 + (i * i) % 17, y = i * 7 - 60, z = 2000 - i * 71 + (i * 3) % 11;
                    out.append(' ').append(Float.floatToRawIntBits(rs.sampleBlockValueUncached((DensityFunction) f[1], x, y, z)));
                }
                out.append('\n');
            }
            volume(out, rs, r.finalDensity(), "final_density_step1", seed, new DensityVolume(6, 12, 6, 37, -9, -50, 1, 1, 1));
            volume(out, rs, r.finalDensity(), "final_density_cells", seed, new DensityVolume(5, 9, 5, -16, -64, 16, 4, 8, 4));
            volume(out, rs, r.chunkSurfaceLevel(), "chunk_surface_level", seed, new DensityVolume(16, 1, 16, 16, 0, -32, 1, 1, 1));
        }
        System.out.print(out);
    }
}
