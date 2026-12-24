import it.unimi.dsi.fastutil.doubles.DoubleList;
import net.minecraft.util.RandomSource;
import net.minecraft.world.level.levelgen.LegacyRandomSource;
import net.minecraft.world.level.levelgen.XoroshiroRandomSource;
import net.minecraft.world.level.levelgen.densityfunction.DensityBuffer;
import net.minecraft.world.level.levelgen.densityfunction.DensityVolume;
import net.minecraft.world.level.levelgen.synth.*;

/** Prints noise values from the vanilla server's classes, as float and double bits. */
public class NoiseReference {
    static StringBuilder out = new StringBuilder();

    static void sample(String name, Noise n) {
        out.append(name);
        for (int i = 0; i < 40; i++) {
            double x = i * 13.37 - 200.0, y = i * -7.11 + 30.5, z = i * 5.9 - 77.25;
            out.append(' ').append(Float.floatToRawIntBits(n.get(x, y, z)));
        }
        out.append(" |");
        for (int i = 0; i < 10; i++) {
            out.append(' ').append(Float.floatToRawIntBits(n.get(i * 31.3 - 100.0, i * -17.7 + 5.5)));
        }
        out.append(" |");
        double[][] far = {{3.4e7, 5.0, -3.4e7}, {1.0e9, -2.5, 7.0e8}, {-16777216.0, 0.0, 16777215.9}, {0.0, 0.0, 0.0}};
        for (double[] p : far) out.append(' ').append(Float.floatToRawIntBits(n.get(p[0], p[1], p[2])));
        out.append(" |");
        DensityVolume v = new DensityVolume(5, 6, 4, -3, 60, 10, 4, 8, 4);
        DensityBuffer b = DensityBuffer.createUnpooled(v.size());
        n.addToVolume(b, v, 0.37, 0.91, 1.5F);
        n.addToVolume(b, v, 1.1, 0.07, 0.5F);
        for (int i = 0; i < v.size(); i++) out.append(' ').append(Float.floatToRawIntBits(b.get(i)));
        out.append('\n');
    }

    static RandomSource rnd(String kind, long seed) {
        return kind.equals("legacy") ? new LegacyRandomSource(seed) : new XoroshiroRandomSource(seed);
    }

    public static void main(String[] a) {
        net.minecraft.SharedConstants.tryDetectVersion();
        net.minecraft.server.Bootstrap.bootStrap();
        for (String kind : new String[]{"xoro", "legacy"}) {
            for (long seed : new long[]{0L, 42L, -987654321L}) {
                sample("perlin " + kind + " " + seed, new PerlinNoise(rnd(kind, seed)));
                sample("smeared " + kind + " " + seed, new SmearedPerlinNoise(rnd(kind, seed), 0.4));
            }
        }
        // name, firstOctave-or-baseOctave, amplitudes
        double[][] amps = {{1.0}, {1.0, 1.0, 0.0, 1.0}, {1.5, 0.0, 2.0, 0.5, 1.0}, {1.0, 1.0, 1.0}};
        int[] first = {-7, -9, -3, 0};
        for (int i = 0; i < amps.length; i++) {
            for (String kind : new String[]{"xoro", "legacy"}) {
                NormalNoise n = NormalNoise.createParity(first[i], amps[i]);
                sample("normal-parity " + i + " " + kind, n.create(rnd(kind, 1234L + i)));
            }
        }
        NormalNoise.Builder b = NormalNoise.builder().setBaseOctave(-5).setOctaveCount(4).setBaseAmplitude(2.5);
        sample("normal-enabled xoro", b.build().create(rnd("xoro", 7)));
        sample("normal-disabled xoro", NormalNoise.builder().setBaseOctave(-4).setOctaveCount(3).setNormalize(false).build().create(rnd("xoro", 7)));
        sample("normal-legacy xoro", NormalNoise.builder().setBaseOctave(-6).setOctaveCount(4).setAmplitudeModifier(1, 0.0).setLegacyNormalization().build().create(rnd("xoro", 7)));
        BlendedNoise bn = new BlendedNoise(0.25, 0.125, 80.0, 160.0, 8.0);
        for (String kind : new String[]{"xoro", "legacy"}) {
            BlendedNoise.FbmSet s = bn.createFbmSet(rnd(kind, 99L));
            sample("blended-min " + kind, s.minLimitNoise());
            sample("blended-max " + kind, s.maxLimitNoise());
            sample("blended-main " + kind, s.mainNoise());
        }
        System.out.print(out);
    }
}
