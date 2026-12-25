import com.infernalsuite.asp.api.world.SlimeWorld;
import com.infernalsuite.asp.api.world.properties.SlimeProperties;
import com.infernalsuite.asp.api.world.properties.SlimePropertyMap;
import com.infernalsuite.asp.serialization.anvil.AnvilImportData;
import com.infernalsuite.asp.serialization.anvil.AnvilWorldReader;
import com.infernalsuite.asp.serialization.slime.SlimeSerializer;
import com.infernalsuite.asp.serialization.slime.reader.SlimeWorldReaderRegistry;
import java.nio.file.Files;
import java.nio.file.Path;

/**
 * The Slime library of AdvancedSlimePaper as a command, for the tests of `slime:storage`:
 * `import <anvil world folder> <out.slime>` writes a Slime file as the tool's importer does, and
 * `rewrite <in.slime> <out.slime>` loads a file as the tool's server does and saves it again.
 */
public class SlimeTool {
    public static void main(String[] args) throws Exception {
        SlimeWorld world = switch (args[0]) {
            case "import" -> AnvilWorldReader.INSTANCE_NO_CONVERSION.readFromData(
                    new AnvilImportData(Path.of(args[1]), "world", null));
            case "rewrite" -> SlimeWorldReaderRegistry.readWorld(null, "world",
                    Files.readAllBytes(Path.of(args[1])), keepEverything(), false);
            default -> throw new IllegalArgumentException("unknown command " + args[0]);
        };
        Files.write(Path.of(args[2]), SlimeSerializer.serialize(world));
        System.out.println(world.getChunkStorage().size() + " chunks");
    }

    /** The tool saves points of interest and ticks only of a world whose settings ask for them. */
    private static SlimePropertyMap keepEverything() {
        SlimePropertyMap properties = new SlimePropertyMap();
        properties.setValue(SlimeProperties.SAVE_POI, true);
        properties.setValue(SlimeProperties.SAVE_BLOCK_TICKS, true);
        properties.setValue(SlimeProperties.SAVE_FLUID_TICKS, true);
        return properties;
    }
}
