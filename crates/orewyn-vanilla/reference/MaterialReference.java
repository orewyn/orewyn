import java.util.List;
import net.minecraft.core.Holder;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.core.registries.Registries;
import net.minecraft.resources.Identifier;
import net.minecraft.resources.ResourceKey;
import net.minecraft.world.level.biome.Biome;
import net.minecraft.world.level.biome.BiomeResolver;
import net.minecraft.world.level.block.Blocks;
import net.minecraft.world.level.block.state.BlockState;
import net.minecraft.world.level.levelgen.*;
import net.minecraft.world.level.levelgen.densityfunction.*;
import net.minecraft.world.level.levelgen.material.*;
import net.minecraft.world.level.levelgen.material.condition.AbovePreliminarySurfaceCondition;
import net.minecraft.world.level.levelgen.material.rule.MaterialRule;
import net.minecraft.world.level.levelgen.material.rule.RuleEvaluator;

/** Runs the overworld material rules (without ore veins) over synthetic columns and prints a hash of each result. */
public class MaterialReference {
    static final String[] BIOMES = {"plains", "desert", "badlands", "eroded_badlands", "wooded_badlands", "frozen_ocean", "snowy_plains",
        "ice_spikes", "stony_shore", "windswept_hills", "swamp", "mangrove_swamp", "warm_ocean", "beach", "snowy_beach", "jagged_peaks",
        "stony_peaks", "frozen_peaks", "snowy_slopes", "grove", "dripstone_caves", "lush_caves", "cherry_grove", "meadow", "river",
        "frozen_river", "deep_ocean", "taiga", "old_growth_pine_taiga", "savanna_plateau", "windswept_savanna", "sunflower_plains",
        "ocean", "deep_cold_ocean", "lukewarm_ocean", "cold_ocean", "snowy_taiga", "forest", "dark_forest", "mushroom_fields"};

    public static void main(String[] a) {
        net.minecraft.SharedConstants.tryDetectVersion();
        net.minecraft.server.Bootstrap.bootStrap();
        var lookup = net.minecraft.data.registries.VanillaRegistries.createWorldLookup();
        var noises = lookup.lookupOrThrow(Registries.NOISE);
        var biomes = lookup.lookupOrThrow(Registries.BIOME);
        var rules = lookup.lookupOrThrow(Registries.MATERIAL_RULE);
        var settings = lookup.lookupOrThrow(Registries.NOISE_SETTINGS).getOrThrow(NoiseGeneratorSettings.OVERWORLD).value();
        Holder<Biome>[] holders = new Holder[BIOMES.length];
        for (int i = 0; i < BIOMES.length; i++)
            holders[i] = biomes.getOrThrow(ResourceKey.create(Registries.BIOME, Identifier.withDefaultNamespace(BIOMES[i])));
        BiomeResolver resolver = (x, y, z) -> holders[Math.floorMod((x >> 3) * 7 + (z >> 3) * 13 + (y >> 5) * 3, BIOMES.length)];
        StringBuilder out = new StringBuilder();
        for (long seed : new long[]{42L, -7L}) {
            RandomState rs = RandomState.createForTesting(noises, seed, settings);
            var samplers = rs.samplersWithContext(SamplerContext.builder().enableCaches().build());
            for (int[] origin : new int[][]{{0, 0}, {-160, 320}, {1200, -700}, {-3000, 64}}) {
                MaterialRule rule = MaterialRules.sequence(
                    MaterialRules.getRule(rules, ResourceKey.create(Registries.MATERIAL_RULE, Identifier.withDefaultNamespace("bedrock_floor"))),
                    MaterialRules.ifTrue(AbovePreliminarySurfaceCondition.INSTANCE,
                        MaterialRules.getRule(rules, ResourceKey.create(Registries.MATERIAL_RULE, Identifier.withDefaultNamespace("overworld/surface")))),
                    MaterialRules.getRule(rules, ResourceKey.create(Registries.MATERIAL_RULE, Identifier.withDefaultNamespace("overworld/underground"))),
                    MaterialRules.state(Blocks.STONE.defaultBlockState()));
                DensityVolume volume = new DensityVolume(16, 384, 16, origin[0], -64, origin[1]);
                MaterialRuleContext ctx = new MaterialRuleContext(rs.materialSystem(), rs, volume, samplers, resolver, null);
                RuleEvaluator eval = rule.compile(ctx);
                for (int dx = 0; dx < 16; dx++) for (int dz = 0; dz < 16; dz++) {
                    int x = origin[0] + dx, z = origin[1] + dz;
                    int h = 40 + Math.floorMod(x * 7 + z * 13, 50) + Math.floorMod(x * z, 11);
                    NoiseColumn col = new NoiseColumn(-64, 384);
                    for (int y = -64; y <= 62 || y <= h; y++) {
                        if (y <= h) {
                            boolean cave = y > -50 && y < h - 3 && Math.floorMod(y * 7 + x * 3 + z * 5, 61) < 4;
                            if (!cave) col.setSolid(y);
                        } else col.setFluid(y, Blocks.WATER.defaultBlockState());
                    }
                    ctx.updateXZ(x, z, Math.floorMod(x * 5 + z, 9) - 4, Math.floorMod(x + z * 3, 9) - 4);
                    int solidAbove = 0, fluidHeight = Integer.MIN_VALUE, nextCeiling = Integer.MAX_VALUE;
                    long hash = 7;
                    for (int y = col.topIndexY(); y >= 0; y--) {
                        int blockY = col.blockY(y);
                        BlockState nb = col.getBlockForIndex(y);
                        if (nb == NoiseColumn.AIR) { solidAbove = 0; fluidHeight = Integer.MIN_VALUE; }
                        else if (nb != NoiseColumn.SOLID) { if (fluidHeight == Integer.MIN_VALUE) fluidHeight = blockY + 1; }
                        else {
                            if (y <= nextCeiling) nextCeiling = col.getCeilingBelowIndex(y);
                            solidAbove++;
                            int below = y - nextCeiling + 1;
                            ctx.updateY(solidAbove, below, fluidHeight, blockY);
                            BlockState b = eval.tryApply(x, blockY, z);
                            int code = b == null ? 0 : BuiltInRegistries.BLOCK.getKey(b.getBlock()).toString().hashCode();
                            hash = hash * 31 + (blockY * 131L + code);
                        }
                    }
                    out.append(seed).append(' ').append(x).append(' ').append(z).append(' ').append(h).append(' ').append(hash).append('\n');
                }
            }
        }
        System.out.print(out);
    }
}
