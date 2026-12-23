import java.io.DataInputStream;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.zip.Deflater;

/**
 * The compression of the vanilla server on chunk packets that orewyn built, to compare with
 * `orewyn-net`.
 *
 * Reads a dump of `OREWYN_PACKET_DUMP` (see `crates/orewyn/tests/chunk_cost.rs`): for each
 * packet a big-endian length and its bytes before compression. Compresses each as
 * `CompressionEncoder` of 26.4.1 does: one `Deflater` at the default level for the connection,
 * fed the whole packet and drained into a buffer of 8192 bytes. Prints the best time of the
 * rounds for each packet and the mean size.
 *
 * Usage: java DeflateBench.java DUMP ROUNDS [LEVEL]
 */
public final class DeflateBench {
    public static void main(String[] args) throws IOException {
        List<byte[]> packets = new ArrayList<>();
        try (DataInputStream in = new DataInputStream(Files.newInputStream(Path.of(args[0])))) {
            while (in.available() > 0) {
                byte[] packet = new byte[in.readInt()];
                in.readFully(packet);
                packets.add(packet);
            }
        }
        int rounds = Integer.parseInt(args[1]);
        Deflater deflater = args.length > 2 ? new Deflater(Integer.parseInt(args[2])) : new Deflater();
        byte[] buffer = new byte[8192];
        long best = Long.MAX_VALUE;
        long bytes = 0;
        for (int round = 0; round < rounds; round++) {
            bytes = 0;
            long started = System.nanoTime();
            for (byte[] packet : packets) {
                deflater.setInput(packet);
                deflater.finish();
                while (!deflater.finished()) {
                    bytes += deflater.deflate(buffer);
                }
                deflater.reset();
            }
            best = Math.min(best, (System.nanoTime() - started) / packets.size());
        }
        System.out.println("best: " + best / 1000 + " us for each packet, " + bytes / packets.size() + " bytes");
    }
}
