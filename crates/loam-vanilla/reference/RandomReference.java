import net.minecraft.util.RandomSource;
import net.minecraft.world.level.levelgen.*;

public class RandomReference {
    static void dump(String name, RandomSource r) {
        StringBuilder sb = new StringBuilder(name).append(": ");
        sb.append(r.nextInt()).append(' ').append(r.nextInt(10)).append(' ').append(r.nextInt(16)).append(' ')
          .append(r.nextInt(1000003)).append(' ').append(r.nextLong()).append(' ').append(r.nextBoolean()).append(' ')
          .append(r.nextFloat()).append(' ').append(r.nextDouble()).append(' ')
          .append(r.nextGaussian()).append(' ').append(r.nextGaussian()).append(' ').append(r.nextInt(5, 9)).append(' ')
          .append(r.nextIntBetweenInclusive(-3, 3)).append(' ').append(r.triangle(1.0, 2.0));
        System.out.println(sb);
    }
    public static void main(String[] a) {
        for (long seed : new long[]{0L, 42L, -1L, 8675309L, Long.MIN_VALUE}) {
            dump("legacy " + seed, new LegacyRandomSource(seed));
            dump("xoro " + seed, new XoroshiroRandomSource(seed));
        }
        for (String n : new String[]{"minecraft:terrain", "", "aquifer", "é😀"}) {
            System.out.println("hash " + n + " " + n.hashCode());
        }
        RandomSource l = new LegacyRandomSource(7);
        PositionalRandomFactory lf = l.forkPositional();
        dump("lf.at", lf.at(10, -64, -300000));
        dump("lf.hash", lf.fromHashOf("minecraft:offset"));
        dump("lf.seed", lf.fromSeed(99));
        dump("lfork", l.fork());
        RandomSource x = new XoroshiroRandomSource(7);
        PositionalRandomFactory xf = x.forkPositional();
        dump("xf.at", xf.at(10, -64, -300000));
        dump("xf.hash", xf.fromHashOf("minecraft:offset"));
        dump("xf.hash2", xf.fromHashOf("é😀"));
        dump("xf.seed", xf.fromSeed(99));
        dump("xfork", x.fork());
        System.out.println("getSeed " + net.minecraft.util.Mth.getSeed(10, -64, -300000) + " " + net.minecraft.util.Mth.getSeed(-7, 300, 123456789));
        Random2();
    }
    static void Random2() {
        java.util.Random j = new java.util.Random(12345);
        System.out.println("jr " + j.nextInt() + " " + j.nextLong() + " " + j.nextDouble() + " " + j.nextGaussian() + " " + j.nextGaussian());
        RandomSource x = new XoroshiroRandomSource(1);
        x.consumeCount(5);
        System.out.println("consume " + x.nextLong());
        RandomSource l = new LegacyRandomSource(1);
        l.consumeCount(5);
        System.out.println("consumeL " + l.nextLong());
    }
}
