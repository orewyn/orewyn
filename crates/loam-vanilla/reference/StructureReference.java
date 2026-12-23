import java.util.*;
import java.util.concurrent.ForkJoinPool;
import net.minecraft.core.*;
import net.minecraft.core.registries.Registries;
import net.minecraft.resources.ResourceKey;
import net.minecraft.world.level.biome.BiomeSource;
import net.minecraft.world.level.biome.TheEndBiomeSource;
import net.minecraft.resources.RegistryDataLoader;
import net.minecraft.server.RegistryLayer;
import net.minecraft.server.packs.PackType;
import net.minecraft.server.packs.repository.ServerPacksSource;
import net.minecraft.server.packs.resources.MultiPackResourceManager;
import net.minecraft.tags.TagLoader;
import net.minecraft.util.datafix.DataFixers;
import net.minecraft.world.level.ChunkPos;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.LevelHeightAccessor;
import net.minecraft.world.level.biome.MultiNoiseBiomeSource;
import net.minecraft.world.level.biome.MultiNoiseBiomeSourceParameterLists;
import net.minecraft.world.level.chunk.ChunkGeneratorStructureState;
import net.minecraft.world.level.levelgen.*;
import net.minecraft.world.level.levelgen.densityfunction.SamplerContext;
import net.minecraft.world.level.levelgen.structure.*;
import net.minecraft.world.level.levelgen.structure.placement.*;
import net.minecraft.world.level.levelgen.structure.templatesystem.StructureTemplateManager;
import net.minecraft.world.level.levelgen.structure.templatesystem.loader.ResourceManagerTemplateSource;
import net.minecraft.world.level.storage.LevelStorageSource;

/**
 * Prints where the vanilla server puts structures, computed with its own classes. The first
 * argument takes the overworld's lines:
 * `ring` (stronghold ring positions), `place` (placement chunks before the biome check), `start`
 * (structure starts), `piece` (the pieces of jigsaw starts), and `beard` with its `sample`
 * lines (beardifier values). The second takes the `try` and `piece` lines of the Nether and
 * the End, each `try` line with its dimension and the start's generation point.
 */
public class StructureReference {
    public static void main(String[] a) throws Exception {
        net.minecraft.SharedConstants.tryDetectVersion();
        net.minecraft.server.Bootstrap.bootStrap();
        var packs = new MultiPackResourceManager(PackType.SERVER_DATA, List.of(ServerPacksSource.createVanillaPackSource().fullResources()));
        var layers = RegistryLayer.createRegistryAccess();
        var staticTags = TagLoader.loadTagsForExistingRegistries(packs, layers.getLayer(RegistryLayer.STATIC));
        var context = TagLoader.buildUpdatedLookups(layers.getAccessForLoading(RegistryLayer.WORLD), staticTags);
        var world = RegistryDataLoader.load(packs, context, RegistryDataLoader.WORLD_REGISTRIES, ForkJoinPool.commonPool()).join();
        var all = new ArrayList<HolderLookup.RegistryLookup<?>>(context);
        world.listRegistries().forEach(all::add);
        var lookup = HolderLookup.Provider.create(all.stream());
        staticTags.forEach(t -> t.apply());

        var settings = lookup.lookupOrThrow(Registries.NOISE_SETTINGS).getOrThrow(NoiseGeneratorSettings.OVERWORLD);
        var biomeSource = MultiNoiseBiomeSource.createFromPreset(
            lookup.lookupOrThrow(Registries.MULTI_NOISE_BIOME_SOURCE_PARAMETER_LIST).getOrThrow(MultiNoiseBiomeSourceParameterLists.OVERWORLD));
        var generator = new NoiseBasedChunkGenerator(biomeSource, settings);
        var sets = lookup.lookupOrThrow(Registries.STRUCTURE_SET);
        var tmp = java.nio.file.Files.createTempDirectory("structref");
        var access = LevelStorageSource.createDefault(tmp).createAccess("w");
        var templates = new StructureTemplateManager(packs, access, DataFixers.getDataFixer(),
            lookup.lookupOrThrow(Registries.BLOCK));
        var height = LevelHeightAccessor.create(-64, 384);
        var out = new java.io.PrintStream(new java.io.FileOutputStream(a[0]));

        List<String> names = sets.listElementIds().map(k -> k.identifier().getPath()).sorted().toList();
        long[] seeds = {42L, -7L, 123456789012L};
        for (long seed : seeds) {
            RandomState rs = RandomState.createForGenerator(lookup.lookupOrThrow(Registries.NOISE), seed, generator, height);
            var state = ChunkGeneratorStructureState.createForNormal(rs, seed, ChunkPos.ZERO, biomeSource, sets);
            var sampler = rs.createClimateSampler(SamplerContext.builder().enableCaches().build());
            state.ensureStructuresGenerated();
            var rings = (ConcentricRingsStructurePlacement) sets.getOrThrow(BuiltinStructureSets.STRONGHOLDS).value().placement();
            for (ChunkPos p : state.getRingPositionsFor(rings)) out.println("ring " + seed + " " + p.x() + " " + p.z());
            for (String name : names) {
                var set = sets.getOrThrow(net.minecraft.resources.ResourceKey.create(Registries.STRUCTURE_SET,
                    net.minecraft.resources.Identifier.withDefaultNamespace(name)));
                var placement = set.value().placement();
                // Placement chunks, before biomes, in a square around the origin.
                int r = name.equals("nether_fossils") ? 16 : 60;
                for (int x = -r; x < r; x++) for (int z = -r; z < r; z++)
                    if (placement.isStructureChunk(state, x, z)) out.println("place " + seed + " " + name + " " + x + " " + z);
                if (!state.possibleStructureSets().contains(set)) continue;
                int radius = switch (name) {
                    case "woodland_mansions" -> 400;
                    case "mineshafts", "buried_treasures" -> 100;
                    case "strongholds" -> 160;
                    default -> 130;
                };
                int found = 0, pieces = 0, tries = 0;
                for (int x = -radius; x < radius && found < 10; x++) for (int z = -radius; z < radius && found < 10; z++) {
                    if (!placement.isStructureChunk(state, x, z)) continue;
                    var pos = new ChunkPos(x, z);
                    var start = set.value().tryGenerateStartInChunk(generator, lookup, state, pos, height, templates, Level.OVERWORLD, sampler);
                    if (tries++ > 40 && found > 0 && tries % 4 != 0) continue;
                    out.print("try " + seed + " " + name + " " + x + " " + z + " ");
                    if (start == null) { out.println("-"); continue; }
                    found++;
                    var id = lookup.lookupOrThrow(Registries.STRUCTURE).listElements()
                        .filter(h -> h.value() == start.getStructure()).findFirst().get().key().identifier().getPath();
                    var bb = start.getPieces().get(0).getBoundingBox();
                    out.println(id + " " + box(bb) + " " + start.getPieces().size());
                    if (start.getStructure().type() == StructureType.JIGSAW && pieces++ < 1) pieces(out, start);
                }
            }
        }
        beard(out);
        out.close();
        var dims = new java.io.PrintStream(new java.io.FileOutputStream(a[1]));
        var presets = lookup.lookupOrThrow(Registries.MULTI_NOISE_BIOME_SOURCE_PARAMETER_LIST);
        var noise = lookup.lookupOrThrow(Registries.NOISE_SETTINGS);
        dimension(dims, "nether", lookup, templates, seeds,
            MultiNoiseBiomeSource.createFromPreset(presets.getOrThrow(MultiNoiseBiomeSourceParameterLists.NETHER)),
            noise.getOrThrow(NoiseGeneratorSettings.NETHER), Level.NETHER);
        dimension(dims, "end", lookup, templates, seeds,
            TheEndBiomeSource.create(lookup.lookupOrThrow(Registries.BIOME)),
            noise.getOrThrow(NoiseGeneratorSettings.END), Level.END);
        dims.close();
    }

    /**
     * The starts that the sets of the Nether or the End try near the origin, with the
     * generation point of each start and the pieces of the first jigsaw start of a set.
     */
    static void dimension(java.io.PrintStream out, String dim, HolderLookup.Provider lookup,
            StructureTemplateManager templates, long[] seeds, BiomeSource biomeSource,
            Holder<NoiseGeneratorSettings> settings, ResourceKey<Level> key) {
        var generator = new NoiseBasedChunkGenerator(biomeSource, settings);
        var sets = lookup.lookupOrThrow(Registries.STRUCTURE_SET);
        var height = LevelHeightAccessor.create(0, 256);
        for (long seed : seeds) {
            RandomState rs = RandomState.createForGenerator(lookup.lookupOrThrow(Registries.NOISE), seed, generator, height);
            var state = ChunkGeneratorStructureState.createForNormal(rs, seed, ChunkPos.ZERO, biomeSource, sets);
            var sampler = rs.createClimateSampler(SamplerContext.builder().enableCaches().build());
            state.ensureStructuresGenerated();
            var possible = state.possibleStructureSets().stream()
                .sorted(Comparator.comparing(h -> h.unwrapKey().orElseThrow().identifier().getPath())).toList();
            for (var set : possible) {
                String name = set.unwrapKey().orElseThrow().identifier().getPath();
                int found = 0, pieces = 0, tries = 0;
                for (int x = -130; x < 130 && found < 12; x++) for (int z = -130; z < 130 && found < 12; z++) {
                    if (!set.value().placement().isStructureChunk(state, x, z)) continue;
                    var pos = new ChunkPos(x, z);
                    var start = set.value().tryGenerateStartInChunk(generator, lookup, state, pos, height, templates, key, sampler);
                    if (start == null && tries++ > 30 && tries % 8 != 0) continue;
                    out.print("try " + dim + " " + seed + " " + name + " " + x + " " + z + " ");
                    if (start == null) { out.println("-"); continue; }
                    found++;
                    var structure = start.getStructure();
                    var id = lookup.lookupOrThrow(Registries.STRUCTURE).listElements()
                        .filter(h -> h.value() == structure).findFirst().get().key().identifier().getPath();
                    var context = new Structure.GenerationContext(lookup, generator, biomeSource, sampler, rs,
                        templates, seed, pos, height, structure.biomes()::contains);
                    var point = structure.findValidGenerationPoint(context).orElseThrow().position();
                    var bb = start.getPieces().get(0).getBoundingBox();
                    out.println(id + " " + point.getX() + " " + point.getY() + " " + point.getZ() + " "
                        + box(bb) + " " + start.getPieces().size());
                    if (structure.type() == StructureType.JIGSAW && pieces++ < 1) pieces(out, start);
                }
            }
        }
    }

    static void pieces(java.io.PrintStream out, StructureStart start) {
        for (var piece : start.getPieces()) {
            var pool = (PoolElementStructurePiece) piece;
            var element = pool.getElement().toString();
            if (element.startsWith("Feature") || element.startsWith("List")) element = element.substring(0, element.indexOf('['));
            out.println("piece " + box(piece.getBoundingBox()) + " " + pool.getRotation().name() + " " + element.replace(' ', '_'));
        }
    }

    /** Beardifier values around made-up pieces, one group per terrain adaptation. */
    static void beard(java.io.PrintStream out) {
        var random = new java.util.Random(5);
        var kinds = new TerrainAdjustment[]{TerrainAdjustment.BURY, TerrainAdjustment.BEARD_THIN,
            TerrainAdjustment.BEARD_BOX, TerrainAdjustment.ENCAPSULATE};
        for (var kind : kinds) {
            int delta = random.nextInt(4);
            var box = new BoundingBox(random.nextInt(8), 60 + random.nextInt(4), random.nextInt(8),
                10 + random.nextInt(8), 68 + random.nextInt(4), 10 + random.nextInt(8));
            var junction = new net.minecraft.world.level.levelgen.structure.pools.JigsawJunction(
                box.maxX() + 3, box.minY() + 1, box.maxZ() + 2, 0,
                net.minecraft.world.level.levelgen.structure.pools.StructureTemplatePool.Projection.RIGID);
            var all = BoundingBox.encapsulating(box, new BoundingBox(new BlockPos(junction.getSourceX(),
                junction.getSourceGroundY(), junction.getSourceZ())));
            var beard = new Beardifier(List.of(new Beardifier.Rigid(box, kind, delta)), List.of(junction), all.inflatedBy(24));
            out.println("beard " + kind.getSerializedName() + " " + box(box) + " " + delta + " "
                + junction.getSourceX() + " " + junction.getSourceGroundY() + " " + junction.getSourceZ());
            for (int i = 0; i < 40; i++) {
                int x = box.minX() - 8 + random.nextInt(box.getXSpan() + 16);
                int y = box.minY() - 8 + random.nextInt(box.getYSpan() + 16);
                int z = box.minZ() - 8 + random.nextInt(box.getZSpan() + 16);
                float value = beard.sampleValue(SamplerContext.EMPTY_UNCACHED, x, y, z);
                out.println("sample " + x + " " + y + " " + z + " " + Float.floatToIntBits(value));
            }
        }
    }

    static String box(BoundingBox b) {
        return b.minX() + " " + b.minY() + " " + b.minZ() + " " + b.maxX() + " " + b.maxY() + " " + b.maxZ();
    }
}
