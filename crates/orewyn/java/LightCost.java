import java.io.BufferedInputStream;
import java.io.DataInputStream;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import net.minecraft.SharedConstants;
import net.minecraft.server.Bootstrap;

/**
 * Times the vanilla light engine on the block changes that the {@code light_cost} test of
 * {@code orewyn} times, on the same terrain. The test writes the input file.
 *
 * Usage: java -cp SERVER_CLASSPATH LightCost.java FILE
 */
public final class LightCost {
    private static final int SECTIONS = 24;

    public static void main(String[] args) throws Exception {
        SharedConstants.tryDetectVersion();
        Bootstrap.bootStrap();
        Bootstrap.validate();
        try (var in = new DataInputStream(new BufferedInputStream(Files.newInputStream(Path.of(args[0]))))) {
            int mx = in.readInt(), mz = in.readInt();
            int[][][] blocks = new int[9][SECTIONS][4096];
            for (int[][] chunk : blocks) {
                for (int[] section : chunk) {
                    for (int i = 0; i < section.length; i++) {
                        section[i] = in.readInt();
                    }
                }
            }
            var world = LightOracle.world(LightOracle.factory(), blocks, mx, mz, true, LightOracle.Kind.OVERWORLD);
            for (int n = in.readInt(); n > 0; n--) {
                String name = in.readUTF();
                apply(world, changes(in));
                int[][] there = changes(in), back = changes(in);
                run(world, there, back, Integer.getInteger("warmup", 3000));
                long nanos = run(world, there, back, Integer.getInteger("rounds", 2000));
                System.out.printf("%s: vanilla %.1f us%n", name, nanos / 1000.0 / Integer.getInteger("rounds", 2000));
            }
        }
    }

    private static int[][] changes(DataInputStream in) throws IOException {
        int[][] changes = new int[in.readInt()][4];
        for (int[] change : changes) {
            for (int i = 0; i < 4; i++) {
                change[i] = in.readInt();
            }
        }
        return changes;
    }

    /** Makes the changes and returns the nanoseconds that the engine took. */
    private static long apply(LightOracle.World world, int[][] changes) {
        // Setting the blocks is part of the time for vanilla: it is a few nanoseconds for each.
        long start = System.nanoTime();
        for (int[] c : changes) {
            world.set(c[0], c[1], c[2], c[3]);
        }
        world.engine().runLightUpdates();
        return System.nanoTime() - start;
    }

    private static long run(LightOracle.World world, int[][] there, int[][] back, int rounds) {
        long nanos = 0;
        for (int i = 0; i < rounds; i++) {
            nanos += apply(world, there);
            nanos += apply(world, back);
        }
        return nanos;
    }
}
