import java.io.BufferedInputStream;
import java.io.DataInputStream;
import java.lang.reflect.Field;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.HashMap;
import java.util.Map;
import net.minecraft.SharedConstants;
import net.minecraft.core.BlockPos;
import net.minecraft.core.Holder;
import net.minecraft.core.IdMapper;
import net.minecraft.core.SectionPos;
import net.minecraft.server.Bootstrap;
import net.minecraft.world.level.BlockGetter;
import net.minecraft.world.level.ChunkPos;
import net.minecraft.world.level.LevelHeightAccessor;
import net.minecraft.world.level.LightLayer;
import net.minecraft.world.level.biome.Biome;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.block.Blocks;
import net.minecraft.world.level.block.entity.BlockEntity;
import net.minecraft.world.level.block.state.BlockState;
import net.minecraft.world.level.chunk.ChunkAccess;
import net.minecraft.world.level.chunk.LevelChunkSection;
import net.minecraft.world.level.chunk.LightChunk;
import net.minecraft.world.level.chunk.LightChunkGetter;
import net.minecraft.world.level.chunk.PalettedContainerFactory;
import net.minecraft.world.level.chunk.ProtoChunk;
import net.minecraft.world.level.chunk.Strategy;
import net.minecraft.world.level.chunk.UpgradeData;
import net.minecraft.world.level.lighting.LevelLightEngine;
import net.minecraft.world.level.material.FluidState;
import net.minecraft.world.level.material.Fluids;

/**
 * The vanilla light engine on terrain that orewyn generated, to compare with `orewyn_vanilla::light`.
 *
 * Reads a dump of `OREWYN_CHUNK_DUMP` (see `crates/orewyn/tests/chunk_cost.rs`): big-endian,
 * the side of the square of chunks, then the block state IDs of each chunk (rows of z, then x,
 * 24 chunk sections of 4096 in `y * 256 + z * 16 + x` order). Each round lights every chunk
 * with a new engine and prints the time for each chunk. Read the last rounds: the first ones
 * are not compiled yet. With `together`, the engine takes the sources of all chunks before it
 * runs once; without, it runs after each chunk, as the vanilla server does.
 *
 * Usage: java -cp <server classpath> LightBench.java DUMP ROUNDS [together]
 */
public final class LightBench {
    private static final int MIN_Y = -64;
    private static final int HEIGHT = 384;
    private static final int SECTIONS = HEIGHT / 16;

    public static void main(String[] args) throws Exception {
        SharedConstants.tryDetectVersion();
        Bootstrap.bootStrap();
        PalettedContainerFactory factory = factory();
        int side;
        int[][][] blocks;
        try (DataInputStream in = new DataInputStream(new BufferedInputStream(Files.newInputStream(Path.of(args[0])), 1 << 20))) {
            side = in.readInt();
            blocks = new int[side * side][SECTIONS][4096];
            for (int[][] chunk : blocks) {
                for (int[] section : chunk) {
                    for (int i = 0; i < 4096; i++) {
                        section[i] = in.readInt();
                    }
                }
            }
        }
        int rounds = Integer.parseInt(args[1]);
        boolean together = args.length > 2;
        long best = Long.MAX_VALUE;
        for (int round = 0; round < rounds; round++) {
            Map<Long, ProtoChunk> chunks = chunks(factory, blocks, side);
            long started = System.nanoTime();
            long sum = light(chunks, side, together);
            long each = (System.nanoTime() - started) / (side * side);
            best = Math.min(best, each);
            System.out.println("round " + round + ": " + each / 1000 + " us for each chunk (" + sum + ")");
        }
        System.out.println("best: " + best / 1000 + " us for each chunk");
    }

    private static Map<Long, ProtoChunk> chunks(PalettedContainerFactory factory, int[][][] blocks, int side) {
        LevelHeightAccessor height = LevelHeightAccessor.create(MIN_Y, HEIGHT);
        Map<Long, ProtoChunk> chunks = new HashMap<>();
        for (int cz = 0; cz < side; cz++) {
            for (int cx = 0; cx < side; cx++) {
                ChunkPos pos = new ChunkPos(cx, cz);
                ProtoChunk chunk = new ProtoChunk(pos, UpgradeData.EMPTY, height, factory, null);
                int[][] sections = blocks[cz * side + cx];
                for (int s = 0; s < SECTIONS; s++) {
                    LevelChunkSection section = chunk.getSection(s);
                    for (int i = 0; i < 4096; i++) {
                        int id = sections[s][i];
                        if (id != 0) {
                            section.setBlockState(i & 15, (i >> 8) & 15, (i >> 4) & 15, Block.stateById(id), false);
                        }
                    }
                }
                chunk.initializeLightSources();
                chunks.put(pos.pack(), chunk);
            }
        }
        return chunks;
    }

    /** Lights every chunk and returns a sum of light levels, so that the work is used. */
    private static long light(Map<Long, ProtoChunk> chunks, int side, boolean together) {
        BlockGetter level = new BlockGetter() {
            @Override
            public BlockEntity getBlockEntity(BlockPos p) {
                return null;
            }

            @Override
            public BlockState getBlockState(BlockPos p) {
                ProtoChunk c = chunks.get(ChunkPos.pack(p.getX() >> 4, p.getZ() >> 4));
                return c == null ? Blocks.VOID_AIR.defaultBlockState() : c.getBlockState(p);
            }

            @Override
            public FluidState getFluidState(BlockPos p) {
                return Fluids.EMPTY.defaultFluidState();
            }

            @Override
            public int getHeight() {
                return HEIGHT;
            }

            @Override
            public int getMinY() {
                return MIN_Y;
            }
        };
        LightChunkGetter getter = new LightChunkGetter() {
            @Override
            public LightChunk getChunkForLighting(int x, int z) {
                return chunks.get(ChunkPos.pack(x, z));
            }

            @Override
            public BlockGetter getLevel() {
                return level;
            }
        };
        LevelLightEngine engine = new LevelLightEngine(getter, true, true);
        for (int cz = 0; cz < side; cz++) {
            for (int cx = 0; cx < side; cx++) {
                ProtoChunk chunk = chunks.get(ChunkPos.pack(cx, cz));
                ChunkPos cp = chunk.getPos();
                LevelChunkSection[] sections = chunk.getSections();
                for (int i = 0; i < sections.length; i++) {
                    if (!sections[i].hasOnlyAir()) {
                        engine.updateSectionStatus(SectionPos.of(cp, chunk.getSectionYFromSectionIndex(i)), false);
                    }
                }
                engine.setLightEnabled(cp, true);
                engine.retainData(cp, true);
                if (!together) {
                    engine.propagateLightSources(cp);
                    engine.runLightUpdates();
                }
            }
        }
        if (together) {
            for (ProtoChunk chunk : chunks.values()) {
                engine.propagateLightSources(chunk.getPos());
            }
            engine.runLightUpdates();
        }
        long sum = 0;
        for (int cx = 0; cx < side; cx++) {
            sum += engine.getLayerListener(LightLayer.SKY).getLightValue(new BlockPos(cx * 16 + 8, 60, 8));
        }
        return sum;
    }

    private static PalettedContainerFactory factory() throws Exception {
        Field f = sun.misc.Unsafe.class.getDeclaredField("theUnsafe");
        f.setAccessible(true);
        sun.misc.Unsafe unsafe = (sun.misc.Unsafe) f.get(null);
        Biome biome = (Biome) unsafe.allocateInstance(Biome.class);
        Holder<Biome> holder = Holder.direct(biome);
        IdMapper<Holder<Biome>> ids = new IdMapper<>();
        ids.add(holder);
        return new PalettedContainerFactory(
            Strategy.createForBlockStates(Block.BLOCK_STATE_REGISTRY),
            Blocks.AIR.defaultBlockState(),
            null,
            holder,
            Strategy.createForNoiseBiomes(ids),
            null,
            Strategy.createForBiomes(ids),
            null);
    }
}
