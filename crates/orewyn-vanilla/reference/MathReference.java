import java.util.Random;

/** Prints StrictMath results for the maths tests. Run from the repository root with the vanilla server on the class path. */
public class MathReference {
    public static void main(String[] a) {
        Random r = new Random(1);
        StringBuilder sb = new StringBuilder();
        double[] fixed = {1e-300, 4.9e-324, 1e-10, 0.1, 0.5, 0.999999, 1.0, 1.0000001, 1.5, 2.0, 10.0, 12345.678, 1e300};
        for (double x : fixed) sb.append("log ").append(Double.doubleToRawLongBits(x)).append(' ').append(Double.doubleToRawLongBits(StrictMath.log(x))).append('\n');
        for (int i = 0; i < 300; i++) {
            double x = r.nextDouble() * (i % 3 == 0 ? 1.0 : (i % 3 == 1 ? 1e6 : 1e-5));
            sb.append("log ").append(Double.doubleToRawLongBits(x)).append(' ').append(Double.doubleToRawLongBits(StrictMath.log(x))).append('\n');
        }
        System.out.print(sb);
    }
}
