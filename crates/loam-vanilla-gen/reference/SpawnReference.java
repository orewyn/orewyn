import net.minecraft.core.registries.Registries;
import net.minecraft.world.level.levelgen.*;
import net.minecraft.world.level.levelgen.densityfunction.*;

/** Runs the vanilla NoiseSpawnFinder for a few seeds and prints the block X and Z it finds. */
public class SpawnReference {
    public static void main(String[] a) {
        net.minecraft.SharedConstants.tryDetectVersion();
        net.minecraft.server.Bootstrap.bootStrap();
        var lookup = net.minecraft.data.registries.VanillaRegistries.createWorldLookup();
        var noises = lookup.lookupOrThrow(Registries.NOISE);
        var settings = lookup.lookupOrThrow(Registries.NOISE_SETTINGS).getOrThrow(NoiseGeneratorSettings.OVERWORLD).value();
        StringBuilder out = new StringBuilder();
        for (long seed : new long[]{42L, -7L, 123456789012L, 0L, 1L, 987654321L, -4611686018427387904L}) {
            RandomState rs = RandomState.createForTesting(noises, seed, settings);
            var samplers = rs.samplersWithContext(SamplerContext.builder().enableCaches().build());
            var pos = NoiseSpawnFinder.findSpawnPosition(settings.spawnTarget(), samplers);
            out.append(seed).append(' ').append(pos.getX()).append(' ').append(pos.getZ()).append('\n');
        }
        System.out.print(out);
    }
}
