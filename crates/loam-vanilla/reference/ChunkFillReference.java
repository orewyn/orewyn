import com.mojang.serialization.Lifecycle;
import java.util.*;
import net.minecraft.core.*;
import net.minecraft.core.registries.Registries;
import net.minecraft.resources.*;
import net.minecraft.util.context.ContextMap;
import net.minecraft.world.level.ChunkPos;
import net.minecraft.world.level.LevelHeightAccessor;
import net.minecraft.world.level.biome.*;
import net.minecraft.world.level.block.Blocks;
import net.minecraft.world.level.block.state.BlockState;
import net.minecraft.world.level.chunk.*;
import net.minecraft.world.level.levelgen.*;
import net.minecraft.world.level.levelgen.densityfunction.*;
import net.minecraft.world.level.levelgen.material.rule.*;
import net.minecraft.world.level.levelgen.material.MaterialRules;

/** Fills chunks with the vanilla ChunkTerrainBuilder: ore veins and stone, no carvers. Prints run lengths of block codes. */
public class ChunkFillReference {
    public static void main(String[] a) throws Exception {
        net.minecraft.SharedConstants.tryDetectVersion();
        net.minecraft.server.Bootstrap.bootStrap();
        var lookup = net.minecraft.data.registries.VanillaRegistries.createWorldLookup();
        var noises = lookup.lookupOrThrow(Registries.NOISE);
        var settings = lookup.lookupOrThrow(Registries.NOISE_SETTINGS).getOrThrow(NoiseGeneratorSettings.OVERWORLD).value();
        var plains = lookup.lookupOrThrow(Registries.BIOME).getOrThrow(Biomes.PLAINS);
        MappedRegistry<Biome> biomes = new MappedRegistry<>(Registries.BIOME, Lifecycle.stable());
        biomes.register(Biomes.PLAINS, plains.value(), net.minecraft.core.RegistrationInfo.BUILT_IN);
        biomes.freeze();
        var factory = PalettedContainerFactory.create(biomes);
        var rules = lookup.lookupOrThrow(Registries.MATERIAL_RULE);
        MaterialRule copper = new MaterialRule.HolderHolder(rules.getOrThrow(ResourceKey.create(Registries.MATERIAL_RULE, Identifier.withDefaultNamespace("overworld/copper_ore_vein"))));
        MaterialRule iron = new MaterialRule.HolderHolder(rules.getOrThrow(ResourceKey.create(Registries.MATERIAL_RULE, Identifier.withDefaultNamespace("overworld/iron_ore_vein"))));
        MaterialRule rule = MaterialRules.sequence(copper, iron, MaterialRules.state(Blocks.STONE.defaultBlockState()));
        int seaLevel = settings.seaLevel();
        var lava = new Aquifer.FluidStatus(-54, Blocks.LAVA.defaultBlockState());
        var sea = new Aquifer.FluidStatus(seaLevel, settings.defaultFluid());
        Aquifer.FluidPicker picker = (x, y, z) -> y < Math.min(-54, seaLevel) ? lava : sea;
        Map<String, Character> codes = new HashMap<>();
        codes.put("Block{minecraft:air}", 'a'); codes.put("Block{minecraft:water}", 'w'); codes.put("Block{minecraft:lava}", 'l');
        codes.put("Block{minecraft:stone}", 's'); codes.put("Block{minecraft:granite}", 'g'); codes.put("Block{minecraft:tuff}", 't');
        codes.put("Block{minecraft:copper_ore}", 'c'); codes.put("Block{minecraft:raw_copper_block}", 'C');
        codes.put("Block{minecraft:deepslate_iron_ore}", 'i'); codes.put("Block{minecraft:raw_iron_block}", 'I');
        StringBuilder out = new StringBuilder();
        LevelHeightAccessor height = LevelHeightAccessor.create(-64, 384);
        for (long seed : new long[]{42L, -7L, 123456789012L}) {
            RandomState rs = RandomState.createForTesting(noises, seed, settings);
            for (int[] c : new int[][]{{0, 0}, {-13, 40}, {5, 5}, {30, -22}, {-60, -9}, {101, 77}, {-3, -48}, {17, 63}}) {
                DensityVolume volume = new DensityVolume(16, 384, 16, c[0] * 16, -64, c[1] * 16);
                ContextMap fields = ContextMap.builder().set(Beardifier.CONTEXT_KEY, Beardifier.EMPTY).build();
                ProtoChunk chunk = new ProtoChunk(new ChunkPos(c[0], c[1]), UpgradeData.EMPTY, height, factory, null);
                try (NoiseChunk nc = new NoiseChunk(rs, volume, fields, settings.noiseRouter().finalDensity(), settings.aquifers().get(), picker)) {
                    var builder = new ChunkTerrainBuilder(rs, nc.cachingSamplers(), nc.volumeWithBlocks(), rule, (x, y, z) -> plains, null);
                    out.append(seed).append(' ').append(c[0]).append(' ').append(c[1]).append(' ');
                    for (int x = 0; x < 16; x++) for (int z = 0; z < 16; z++) {
                        NoiseColumn col = nc.prepareColumn(x, z);
                        builder.fillColumn(chunk, col, volume.blockX(x), volume.blockZ(z), null, nc.aquifer());
                        char prev = 0; int run = 0;
                        for (int y = -64; y < 320; y++) {
                            BlockState s = chunk.getBlockState(new BlockPos(volume.blockX(x), y, volume.blockZ(z)));
                            Character ch = codes.get(s.getBlock().toString());
                            char cc = ch == null ? '?' : ch;
                            if (cc == prev) run++; else { if (run > 0) out.append(prev).append(run); prev = cc; run = 1; }
                        }
                        out.append(prev).append(run).append(',');
                    }
                    out.append('\n');
                }
            }
        }
        System.out.print(out);
    }
}
