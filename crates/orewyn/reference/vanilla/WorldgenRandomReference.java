import net.minecraft.world.level.levelgen.*;

/** The decoration random source: `WorldgenRandom` over Xoroshiro, with the decoration and feature seeds. */
public class WorldgenRandomReference {
    public static void main(String[] a) {
        for (long seed : new long[]{12345L, -7788990011L, 424242424242L}) {
            for (int[] c : new int[][]{{0, 0}, {16, -32}, {-96000, 1600}}) {
                WorldgenRandom r = new WorldgenRandom(new XoroshiroRandomSource(0L));
                long decoration = r.setDecorationSeed(seed, c[0], c[1]);
                StringBuilder sb = new StringBuilder("decoration ").append(seed).append(' ')
                    .append(c[0]).append(' ').append(c[1]).append(": ").append(decoration);
                sb.append(' ').append(r.nextInt(16)).append(' ').append(r.nextInt(7)).append(' ')
                    .append(Float.floatToIntBits(r.nextFloat())).append(' ')
                    .append(Double.doubleToLongBits(r.nextDouble())).append(' ').append(r.nextLong()).append(' ')
                    .append(r.nextBoolean()).append(' ').append(r.nextInt(64)).append(' ').append(r.nextInt());
                r.setFeatureSeed(decoration, 17, 3);
                sb.append(" | ").append(r.nextInt(1000)).append(' ').append(r.nextInt(8)).append(' ')
                    .append(Float.floatToIntBits(r.nextFloat()));
                System.out.println(sb);
            }
        }
    }
}
