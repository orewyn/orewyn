import net.minecraft.core.registries.Registries;
import net.minecraft.resources.Identifier;
import net.minecraft.world.level.block.Blocks;
import net.minecraft.world.level.levelgen.*;
import net.minecraft.world.level.levelgen.densityfunction.*;

/** Runs the vanilla aquifer over chunk volumes with a fixed density and prints one digit for each block. */
public class AquiferReference {
    public static void main(String[] a) {
        net.minecraft.SharedConstants.tryDetectVersion();
        net.minecraft.server.Bootstrap.bootStrap();
        var lookup = net.minecraft.data.registries.VanillaRegistries.createWorldLookup();
        var noises = lookup.lookupOrThrow(Registries.NOISE);
        var settings = lookup.lookupOrThrow(Registries.NOISE_SETTINGS).getOrThrow(NoiseGeneratorSettings.OVERWORLD).value();
        int seaLevel = settings.seaLevel();
        var lava = new Aquifer.FluidStatus(-54, Blocks.LAVA.defaultBlockState());
        var sea = new Aquifer.FluidStatus(seaLevel, settings.defaultFluid());
        Aquifer.FluidPicker picker = (x, y, z) -> y < Math.min(-54, seaLevel) ? lava : sea;
        StringBuilder out = new StringBuilder();
        long[] seeds = {42L, -7L, 123456789012L};
        int[][] chunks = {{0, 0}, {-13, 40}, {200, -75}};
        for (long seed : seeds) {
            RandomState rs = RandomState.createForTesting(noises, seed, settings);
            for (int[] c : chunks) {
                DensityVolume volume = new DensityVolume(16, 384, 16, c[0] * 16, -64, c[1] * 16);
                SamplerContext ctx = SamplerContext.builder().enableCaches().build();
                Aquifer aq = settings.aquifers().get().create(rs.samplersWithContext(ctx),
                    rs.getOrCreateRandomFactory(Identifier.withDefaultNamespace("aquifer")), volume, picker);
                out.append(seed).append(' ').append(c[0]).append(' ').append(c[1]).append(' ');
                for (int x = 0; x < 16; x += 3) for (int z = 0; z < 16; z += 3) for (int y = 383; y >= 0; y -= 2) {
                    int bx = volume.blockX(x), by = volume.blockY(y), bz = volume.blockZ(z);
                    double density = -0.35 + 0.4 * (Math.floorMod(bx * 7 + by * 13 + bz * 29, 100) / 100.0);
                    var s = aq.computeSubstance(bx, by, bz, density);
                    int code = s == NoiseColumn.SOLID ? 0 : s.is(Blocks.AIR) ? 1 : s.is(Blocks.WATER) ? 2 : 3;
                    out.append((char) ('0' + code + (aq.shouldScheduleFluidUpdate() ? 4 : 0)));
                }
                out.append('\n');
            }
        }
        System.out.print(out);
    }
}
