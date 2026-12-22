import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;

/**
 * Prints a hash of the order in which a `HashSet<BlockPos>` yields some position sets, among
 * them sets that collide enough to build tree bins.
 */
public class HashSetReference {
    public static void main(String[] a) {
        net.minecraft.SharedConstants.tryDetectVersion();
        net.minecraft.server.Bootstrap.bootStrap();
        for (int set = 0; set < 7; set++) {
            for (int size : new int[] {5, 13, 40, 90, 200, 400, 900}) {
                var in = new HashSet<net.minecraft.core.BlockPos>();
                var all = positions(set, size);
                all.forEach(in::add);
                long h = 0;
                for (var p : in) h = h * 31 + all.indexOf(p);
                net.minecraft.server.Bootstrap.realStdoutPrintln(set + " " + size + " " + h);
            }
        }
    }

    /** `size` distinct positions; the Rust test builds the same lists. */
    static List<net.minecraft.core.BlockPos> positions(int set, int size) {
        var out = new ArrayList<net.minecraft.core.BlockPos>();
        for (int i = 0; i < size; i++) {
            out.add(switch (set) {
                // A patch: columns in a square, heights that vary.
                case 0 -> new net.minecraft.core.BlockPos(i / 30 - 8, 60 + i * 7 % 9, i % 30 - 8);
                case 1 -> new net.minecraft.core.BlockPos(i / 17 + 4000, -30 + i * 5 % 13, i % 17 - 6000);
                // Everything lands in one bucket of a small table.
                case 2 -> new net.minecraft.core.BlockPos(i * 64, 0, 0);
                case 3 -> new net.minecraft.core.BlockPos(i * 256, 0, 0);
                case 4 -> new net.minecraft.core.BlockPos((size - i) * 128, 0, 0);
                case 5 -> new net.minecraft.core.BlockPos(i * 37 % 1009 * 64, i % 3, 0);
                default -> new net.minecraft.core.BlockPos(i * 1024 + i % 2 * 64, 0, i % 5);
            });
        }
        return out;
    }
}
