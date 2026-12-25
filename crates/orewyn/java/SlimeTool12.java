import com.infernalsuite.asp.serialization.anvil.AnvilImportData;
import com.infernalsuite.asp.serialization.anvil.AnvilWorldReader;
import com.infernalsuite.asp.serialization.slime.SlimeSerializer;
import java.nio.file.Files;
import java.nio.file.Path;

/**
 * The importer of AdvancedSlimePaper 4.0 as a command, for the tests of `slime:storage`:
 * `import <anvil world folder> <out.slime>` writes a Slime file of version 12.
 */
public class SlimeTool12 {
    public static void main(String[] args) throws Exception {
        if (!args[0].equals("import")) {
            throw new IllegalArgumentException("unknown command " + args[0]);
        }
        var world = AnvilWorldReader.INSTANCE.readFromData(
                new AnvilImportData(Path.of(args[1]), "world", null));
        Files.write(Path.of(args[2]), SlimeSerializer.serialize(world));
        System.out.println(world.getChunkStorage().size() + " chunks");
    }
}
