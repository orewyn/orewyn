import java.io.DataOutputStream;
import java.io.IOException;
import java.io.OutputStream;
import java.lang.reflect.Field;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Random;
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
 * The oracle for `orewyn_vanilla::light`: random worlds of 3 by 3 chunks, lit by the vanilla light engine.
 *
 * Writes `scene-<n>.bin` for each scene: big-endian, the chunk x and z of the middle chunk, then
 * the block state IDs of the 9 chunks (rows of z, then x, each 24 chunk sections of 4096 in
 * `y * 256 + z * 16 + x` order), then the sky light and the block light of the middle chunk for
 * 26 chunk sections (one below and one above), one byte for each block.
 *
 * Last come random block changes in and around the middle chunk, made one at a time as vanilla makes
 * them: their number, then x, y, z and state ID of each, then the sky and block light of the middle
 * chunk after all of them.
 *
 * After those, `scene-<n>-nosky.bin` holds scenes of a dimension without sky light: the vanilla
 * engine has no sky layer there, so their sky light is zero.
 *
 * Usage: LightOracle.java OUTDIR SCENES SEED NOSKY_SCENES. Run by `cargo xtask extract-data`.
 */
public final class LightOracle {
    private static final int MIN_Y = -64;
    private static final int HEIGHT = 384;
    private static final int SECTIONS = HEIGHT / 16;
    private static final int CHANGES = 64;

    public static void main(String[] args) throws Exception {
        SharedConstants.tryDetectVersion();
        Bootstrap.bootStrap();
        Bootstrap.validate();
        Path out = Path.of(args[0]);
        Files.createDirectories(out);
        int scenes = Integer.parseInt(args[1]);
        long seed = Long.parseLong(args[2]);
        int darkScenes = Integer.parseInt(args[3]);
        PalettedContainerFactory factory = factory();
        List<Integer> special = special();
        for (int n = 0; n < scenes + darkScenes; n++) {
            Random rng = new Random(seed * 1000003L + n);
            int[][][] blocks = scene(rng, special, n);
            // Light in two orders: all chunks together, and one at a time as vanilla does.
            // The extra scenes are lit as a dimension without sky light.
            boolean sky = n < scenes;
            Lit result = light(factory, blocks, 5 + n, -3 - n, n % 2 == 0, sky, changes(rng, special, blocks));
            String name = "scene-" + n + (sky ? "" : "-nosky") + ".bin";
            try (OutputStream os = Files.newOutputStream(out.resolve(name));
                    DataOutputStream d = new DataOutputStream(new java.io.BufferedOutputStream(os))) {
                d.writeInt(5 + n);
                d.writeInt(-3 - n);
                for (int[][] chunk : blocks) {
                    for (int[] section : chunk) {
                        for (int s : section) {
                            d.writeInt(s);
                        }
                    }
                }
                d.write(result.first()[0]);
                d.write(result.first()[1]);
                d.writeInt(result.changes().size());
                for (int[] c : result.changes()) {
                    for (int v : c) {
                        d.writeInt(v);
                    }
                }
                d.write(result.last()[0]);
                d.write(result.last()[1]);
            }
        }
    }

    /** States whose light behaviour is not the plain kind, to sprinkle through the scenes. */
    private static List<Integer> special() {
        List<Integer> ids = new ArrayList<>();
        for (int id = 0; id < Block.BLOCK_STATE_REGISTRY.size(); id++) {
            BlockState s = Block.BLOCK_STATE_REGISTRY.byId(id);
            boolean shape = s.canOcclude() && s.useShapeForLightOcclusion();
            if (s.getLightEmission() > 0 || shape || (s.getLightDampening() > 0 && s.getLightDampening() < 15)) {
                ids.add(id);
            }
        }
        return ids;
    }

    private static int[][][] scene(Random rng, List<Integer> special, int n) {
        int[][][] chunks = new int[9][SECTIONS][4096];
        int stone = Block.getId(Blocks.STONE.defaultBlockState());
        int water = Block.getId(Blocks.WATER.defaultBlockState());
        int glass = Block.getId(Blocks.GLASS.defaultBlockState());
        int leaves = Block.getId(Blocks.OAK_LEAVES.defaultBlockState());
        int bedrock = Block.getId(Blocks.BEDROCK.defaultBlockState());
        double fx = 0.02 + rng.nextDouble() * 0.08;
        double fz = 0.02 + rng.nextDouble() * 0.08;
        double px = rng.nextDouble() * 100, pz = rng.nextDouble() * 100;
        int base = rng.nextInt(120) - 40;
        int amp = 4 + rng.nextInt(40);
        int sea = base + rng.nextInt(10) - 5;
        double holes = rng.nextDouble() * 0.12;
        double sprinkle = rng.nextDouble() * (n % 3 == 0 ? 0.05 : 0.01);
        double cave = 0.6 + rng.nextDouble() * 1.2;
        double island = 0.5 + rng.nextDouble() * 0.5;
        boolean openBottom = n % 5 == 4;
        for (int cz = 0; cz < 3; cz++) {
            for (int cx = 0; cx < 3; cx++) {
                int[][] sections = chunks[cz * 3 + cx];
                for (int lx = 0; lx < 16; lx++) {
                    for (int lz = 0; lz < 16; lz++) {
                        int wx = cx * 16 + lx, wz = cz * 16 + lz;
                        int h = base + (int) (amp * (Math.sin(wx * fx + px) * Math.cos(wz * fz + pz)));
                        for (int y = MIN_Y; y < MIN_Y + HEIGHT; y++) {
                            int state = 0;
                            if (y <= h) {
                                state = stone;
                                if (y == MIN_Y && !openBottom) {
                                    state = bedrock;
                                } else if (y == MIN_Y) {
                                    state = 0;
                                } else if (rng.nextDouble() < holes) {
                                    state = 0;
                                }
                            } else if (y <= sea) {
                                state = water;
                            } else if (y <= h + 6 && rng.nextDouble() < 0.02) {
                                state = rng.nextBoolean() ? glass : leaves;
                            }
                            if (rng.nextDouble() < sprinkle) {
                                state = special.get(rng.nextInt(special.size()));
                            }
                            double wob = Math.sin(wx * 0.15) + Math.sin(y * 0.2) + Math.cos(wz * 0.17 + y * 0.1);
                            if (y <= h && y > MIN_Y && wob > cave) {
                                state = 0;
                            } else if (y > h && y < h + 40 && wob < -island * 2.2) {
                                state = stone;
                            }
                            // carve a few vertical shafts and tunnels
                            if ((wx * 7 + wz * 13 + n) % 29 == 0 && y <= h && y > h - 40) {
                                state = 0;
                            }
                            int idx = ((y - MIN_Y) & 15) << 8 | (lz << 4) | lx;
                            sections[(y - MIN_Y) >> 4][idx] = state;
                        }
                    }
                }
            }
        }
        return chunks;
    }

    /** The light before and after the changes, and the changes as x, y, z and state ID. */
    private record Lit(byte[][] first, List<int[]> changes, byte[][] last) {}

    /**
     * Changes as x, y, z (x and z from the corner of the 3 by 3 chunks) and state ID: half of them
     * break or cover the top block of a column, the rest set any state near it.
     */
    private static List<int[]> changes(Random rng, List<Integer> special, int[][][] blocks) {
        List<int[]> changes = new ArrayList<>();
        int stone = Block.getId(Blocks.STONE.defaultBlockState());
        for (int n = 0; n < CHANGES; n++) {
            int x = 8 + rng.nextInt(32), z = 8 + rng.nextInt(32);
            int[][] sections = blocks[(z >> 4) * 3 + (x >> 4)];
            int top = HEIGHT - 1;
            while (top > 0 && sections[top >> 4][(top & 15) << 8 | (z & 15) << 4 | (x & 15)] == 0) {
                top--;
            }
            boolean atTop = rng.nextBoolean();
            int y = atTop ? top + rng.nextInt(2) : top - 24 + rng.nextInt(32);
            y = Math.max(0, Math.min(HEIGHT - 1, y));
            int state = switch (rng.nextInt(3)) {
                case 0 -> 0;
                case 1 -> stone;
                default -> special.get(rng.nextInt(special.size()));
            };
            changes.add(new int[] {x, MIN_Y + y, z, state});
        }
        return changes;
    }

    private static byte[][] middle(LevelLightEngine engine, int mx, int mz) {
        byte[][] out = new byte[2][(SECTIONS + 2) * 4096];
        for (int s = 0; s < SECTIONS + 2; s++) {
            for (int i = 0; i < 4096; i++) {
                BlockPos p = new BlockPos(mx * 16 + (i & 15), MIN_Y - 16 + s * 16 + ((i >> 8) & 15), mz * 16 + ((i >> 4) & 15));
                out[0][s * 4096 + i] = (byte) engine.getLayerListener(LightLayer.SKY).getLightValue(p);
                out[1][s * 4096 + i] = (byte) engine.getLayerListener(LightLayer.BLOCK).getLightValue(p);
            }
        }
        return out;
    }

    static PalettedContainerFactory factory() throws Exception {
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

    /** A world of 3 by 3 chunks and the vanilla engine that lit it. */
    record World(Map<Long, ProtoChunk> chunks, LevelLightEngine engine) {
        /** Puts a block (x, y, z, state ID) and tells the engine, as {@code LevelChunk.setBlockState} does. */
        void set(int x, int y, int z, int state) {
            ProtoChunk chunk = chunks.get(ChunkPos.pack(x >> 4, z >> 4));
            int index = (y - MIN_Y) >> 4;
            chunk.getSection(index).setBlockState(x & 15, y & 15, z & 15, Block.stateById(state), false);
            engine.updateSectionStatus(
                SectionPos.of(chunk.getPos(), chunk.getSectionYFromSectionIndex(index)),
                chunk.getSection(index).hasOnlyAir());
            chunk.getSkyLightSources().update(chunk, x & 15, y, z & 15);
            engine.checkBlock(new BlockPos(x, y, z));
        }
    }

    /** The blocks around the chunk (mx, mz), lit with all chunks together or one at a time. */
    static World world(PalettedContainerFactory factory, int[][][] blocks, int mx, int mz, boolean together, boolean sky) {
        LevelHeightAccessor height = LevelHeightAccessor.create(MIN_Y, HEIGHT);
        Map<Long, ProtoChunk> chunks = new HashMap<>();
        for (int cz = 0; cz < 3; cz++) {
            for (int cx = 0; cx < 3; cx++) {
                ChunkPos pos = new ChunkPos(mx - 1 + cx, mz - 1 + cz);
                ProtoChunk chunk = new ProtoChunk(pos, UpgradeData.EMPTY, height, factory, null);
                int[][] sections = blocks[cz * 3 + cx];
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
        LevelLightEngine engine = new LevelLightEngine(getter, true, sky);
        List<ProtoChunk> order = new ArrayList<>();
        // The middle chunk goes last when lighting one at a time, so it has to pull light in.
        for (int cz = 0; cz < 3; cz++) {
            for (int cx = 0; cx < 3; cx++) {
                if (cx != 1 || cz != 1) {
                    order.add(chunks.get(ChunkPos.pack(mx - 1 + cx, mz - 1 + cz)));
                }
            }
        }
        order.add(chunks.get(ChunkPos.pack(mx, mz)));
        for (ProtoChunk chunk : order) {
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
        if (together) {
            for (ProtoChunk chunk : order) {
                engine.propagateLightSources(chunk.getPos());
            }
            engine.runLightUpdates();
        }
        return new World(chunks, engine);
    }

    private static Lit light(PalettedContainerFactory factory, int[][][] blocks, int mx, int mz, boolean together, boolean sky,
            List<int[]> changes) {
        World world = world(factory, blocks, mx, mz, together, sky);
        LevelLightEngine engine = world.engine();
        byte[][] first = middle(engine, mx, mz);
        List<int[]> made = new ArrayList<>();
        for (int[] c : changes) {
            int x = (mx - 1) * 16 + c[0], y = c[1], z = (mz - 1) * 16 + c[2];
            world.set(x, y, z, c[3]);
            engine.runLightUpdates();
            made.add(new int[] {x, y, z, c[3]});
        }
        return new Lit(first, made, middle(engine, mx, mz));
    }
}
