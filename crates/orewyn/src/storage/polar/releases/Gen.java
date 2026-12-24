import java.lang.reflect.*;
import java.nio.file.*;
import java.util.*;

/** Writes one world with the Polar release on the class path. */
public class Gen {
    static Class<?> c(String name) throws Exception { return Class.forName("net.hollowcube.polar." + name); }

    static Constructor<?> widest(Class<?> type) {
        return Arrays.stream(type.getConstructors()).max(Comparator.comparingInt(Constructor::getParameterCount)).get();
    }

    static Object constant(Class<?> type, String name) {
        for (Object e : type.getEnumConstants()) if (((Enum<?>) e).name().equals(name)) return e;
        throw new IllegalStateException(name);
    }

    static Object section(boolean blocks, String second, int biomes) throws Exception {
        if (!blocks) return c("PolarSection").getConstructor().newInstance();
        int[] data = new int[4096];
        data[0] = 1;
        int[] biomeData = new int[biomes];
        biomeData[0] = 1;
        var made = widest(c("PolarSection"));
        byte[] light = new byte[2048];
        light[0] = 0x0f;
        List<Object> arrays = new ArrayList<>(List.of(new String[] {"minecraft:stone", second}, data,
                new String[] {"minecraft:plains", "minecraft:desert"}, biomeData));
        for (var type : Arrays.asList(made.getParameterTypes()).subList(4, made.getParameterCount()))
            arrays.add(type.isEnum() ? constant(type, "PRESENT") : light);
        return made.newInstance(arrays.toArray());
    }

    static Object blockEntity(Class<?> type) throws Exception {
        var made = type.getConstructors()[0];
        Class<?> nbt = made.getParameterTypes()[4];
        Object data;
        if (nbt.getName().startsWith("net.kyori")) {
            data = nbt.getMethod("empty").invoke(null);
            data = nbt.getMethod("putString", String.class, String.class).invoke(data, "CustomName", "old");
        } else {
            // Hephaistos: an immutable compound made from a map.
            var string = Class.forName("org.jglrxavpok.hephaistos.nbt.NBTString");
            data = Class.forName("org.jglrxavpok.hephaistos.nbt.NBT").getMethod("Compound", Map.class)
                    .invoke(null, Map.of("CustomName", string.getConstructor(String.class).newInstance("old")));
        }
        return made.newInstance(1, 64, 0, "minecraft:chest", data);
    }

    public static void main(String[] args) throws Exception {
        String out = args[0];
        short version = Short.parseShort(args[1]);
        int dataVersion = Integer.parseInt(args[2]);
        String grass = version > 0 && version < 5 ? "minecraft:grass" : "minecraft:short_grass";
        if (args.length > 3) grass = args[3];
        int biomes = version >= 8 ? 4096 : 64;

        Object sections = Array.newInstance(c("PolarSection"), 24);
        for (int i = 0; i < 24; i++) Array.set(sections, i, section(i == 0, grass, biomes));
        var chunkMade = widest(c("PolarChunk"));
        List<Object> chunkArgs = new ArrayList<>(List.of(0, 0, sections,
                List.of(blockEntity(c("PolarChunk$BlockEntity")))));
        var types = chunkMade.getParameterTypes();
        for (int i = 4; i < types.length; i++) {
            if (types[i] == byte[].class) chunkArgs.add(new byte[] {7, 8, 9}); // user data
            else chunkArgs.add(Array.newInstance(types[i].getComponentType(), 32)); // heightmaps
        }
        Object chunk = chunkMade.newInstance(chunkArgs.toArray());

        var worldMade = widest(c("PolarWorld"));
        List<Object> worldArgs = new ArrayList<>();
        var w = worldMade.getParameterTypes();
        int bytes = 0;
        for (int i = 0; i < w.length; i++) {
            if (w[i] == short.class) worldArgs.add(version);
            else if (w[i] == int.class) worldArgs.add(dataVersion);
            else if (w[i].isEnum()) worldArgs.add(constant(w[i], "ZSTD"));
            else if (w[i] == byte.class) worldArgs.add((byte) (bytes++ == 0 ? (w.length > 5 && w[0] == byte.class ? 1 : -4) : 19));
            else if (w[i] == byte[].class) worldArgs.add(new byte[] {1, 2, 3});
            else worldArgs.add(List.of(chunk));
        }
        if (w[0] == byte.class && w[1] == byte.class) { // 1.0: major, minor, compression, min, max
            worldArgs = new ArrayList<>(List.of((byte) 1, (byte) 0, constant(w[2], "ZSTD"), (byte) -4, (byte) 19, List.of(chunk)));
        }
        Object world = worldMade.newInstance(worldArgs.toArray());
        byte[] file = (byte[]) c("PolarWriter").getMethod("write", c("PolarWorld")).invoke(null, world);
        Files.write(Path.of(out), file);
        System.out.println(out + " " + file.length + " " + HexFormat.of().formatHex(file, 0, 12));
    }
}
