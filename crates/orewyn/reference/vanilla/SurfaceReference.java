import java.lang.reflect.Method;
import net.minecraft.core.BlockPos;
import net.minecraft.core.registries.Registries;
import net.minecraft.resources.Identifier;
import net.minecraft.resources.ResourceKey;
import net.minecraft.world.level.biome.Biomes;
import net.minecraft.world.level.block.Blocks;
import net.minecraft.world.level.block.state.BlockState;
import net.minecraft.world.level.chunk.BlockColumn;
import net.minecraft.world.level.levelgen.*;
import net.minecraft.world.level.levelgen.material.MaterialSystem;

/** Prints the surface depth, the clay bands and the surface extensions of the vanilla server. */
public class SurfaceReference {
    static int code(BlockState s) {
        if (s == null) return 9;
        if (s.is(Blocks.AIR) || s.isAir()) return 0;
        if (s.is(Blocks.WATER)) return 1;
        if (s.is(Blocks.STONE)) return 2;
        if (s.is(Blocks.PACKED_ICE)) return 3;
        if (s.is(Blocks.SNOW_BLOCK)) return 4;
        return 8;
    }

    public static void main(String[] a) throws Exception {
        net.minecraft.SharedConstants.tryDetectVersion();
        net.minecraft.server.Bootstrap.bootStrap();
        var lookup = net.minecraft.data.registries.VanillaRegistries.createWorldLookup();
        var noises = lookup.lookupOrThrow(Registries.NOISE);
        var biomes = lookup.lookupOrThrow(Registries.BIOME);
        var settings = lookup.lookupOrThrow(Registries.NOISE_SETTINGS).getOrThrow(NoiseGeneratorSettings.OVERWORLD).value();
        Method depth = MaterialSystem.class.getDeclaredMethod("getSurfaceDepth", int.class, int.class);
        Method secondary = MaterialSystem.class.getDeclaredMethod("getSurfaceSecondary", int.class, int.class);
        Method band = MaterialSystem.class.getDeclaredMethod("getBand", int.class, int.class, int.class);
        depth.setAccessible(true); secondary.setAccessible(true); band.setAccessible(true);
        StringBuilder out = new StringBuilder();
        for (long seed : new long[]{42L, -7L}) {
            RandomState rs = RandomState.createForTesting(noises, seed, settings);
            MaterialSystem ms = rs.materialSystem();
            var ext = ms.surfaceExtensions();
            for (int i = 0; i < 40; i++) {
                int x = i * 37 - 700 + (i * i) % 13, z = 900 - i * 53 + (i * 5) % 7;
                out.append(seed).append(" system ").append(x).append(' ').append(z).append(' ')
                    .append(depth.invoke(ms, x, z)).append(' ')
                    .append(Double.doubleToRawLongBits((double) (Double) secondary.invoke(ms, x, z)));
                for (int y = -64; y < 320; y += 23) out.append(' ').append(((BlockState) band.invoke(ms, x, y, z)).getBlock().getDescriptionId());
                out.append('\n');
            }
            for (int i = 0; i < 300; i++) {
                int x = i * 11 - 1500 + (i * i) % 29, z = 1200 - i * 17 + (i * 7) % 13;
                int h = 55 + (i * 7) % 40;
                NoiseColumn col = new NoiseColumn(-64, 384);
                for (int y = -64; y <= h; y++) col.setSolid(y);
                if (h < 62) for (int y = h + 1; y <= 62; y++) col.setFluid(y, Blocks.WATER.defaultBlockState());
                ext.extendErodedBadlands(col, x, z);
                long hash = 7;
                for (int y = -64; y < 320; y++) hash = hash * 31 + code(col.getBlock(y));
                out.append(seed).append(" badlands ").append(x).append(' ').append(z).append(' ').append(h).append(' ').append(hash).append(' ').append(col.topIndexY()).append('\n');
            }
            for (ResourceKey<net.minecraft.world.level.biome.Biome> biomeKey : java.util.List.of(Biomes.FROZEN_OCEAN, Biomes.DEEP_FROZEN_OCEAN)) {
                var biome = biomes.getOrThrow(biomeKey).value();
                for (int i = 0; i < 300; i++) {
                    int x = i * 13 - 2000 + (i * i) % 31, z = -800 + i * 19 + (i * 3) % 17;
                    int h = 30 + (i * 11) % 30;
                    BlockState[] blocks = new BlockState[384];
                    for (int y = -64; y < 320; y++) {
                        BlockState s = y <= h ? Blocks.STONE.defaultBlockState() : (y < 63 ? Blocks.WATER.defaultBlockState() : Blocks.AIR.defaultBlockState());
                        blocks[y + 64] = s;
                    }
                    BlockColumn bc = new BlockColumn() {
                        public BlockState getBlock(int y) { int k = y + 64; return k >= 0 && k < 384 ? blocks[k] : Blocks.AIR.defaultBlockState(); }
                        public void setBlock(int y, BlockState s) { blocks[y + 64] = s; }
                    };
                    boolean melt = biome.shouldMeltFrozenOceanIcebergSlightly(new BlockPos(x, 63, z), 63);
                    int minSurface = h - 6;
                    ext.extendFrozenOcean(minSurface, biome, bc, x, z, 64);
                    long hash = 7;
                    for (int y = -64; y < 320; y++) hash = hash * 31 + code(blocks[y + 64]);
                    out.append(seed).append(" iceberg ").append(biomeKey.identifier().getPath()).append(' ').append(x).append(' ').append(z).append(' ').append(h).append(' ').append(melt).append(' ').append(hash).append('\n');
                }
            }
        }
        Method adjusted = net.minecraft.world.level.biome.Biome.class.getDeclaredMethod("getHeightAdjustedTemperature", BlockPos.class, int.class);
        adjusted.setAccessible(true);
        for (String name : new String[]{"plains", "frozen_ocean", "deep_frozen_ocean", "snowy_plains", "ice_spikes", "jagged_peaks", "frozen_peaks", "desert", "taiga", "snowy_taiga"}) {
            var biome = biomes.getOrThrow(ResourceKey.create(Registries.BIOME, Identifier.withDefaultNamespace(name))).value();
            for (int i = 0; i < 60; i++) {
                int x = i * 97 - 2500 + (i * i) % 41, z = 3000 - i * 83 + (i * 5) % 19, y = 40 + (i * 13) % 200;
                BlockPos pos = new BlockPos(x, y, z);
                out.append("temp ").append(name).append(' ').append(x).append(' ').append(y).append(' ').append(z).append(' ')
                    .append(Float.floatToRawIntBits((float) (Float) adjusted.invoke(biome, pos, 63))).append(' ')
                    .append(biome.coldEnoughToSnow(pos, 63)).append('\n');
            }
        }
        System.out.print(out);
    }
}
