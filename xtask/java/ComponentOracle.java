import io.netty.buffer.Unpooled;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.HexFormat;
import java.util.List;
import java.util.stream.Stream;
import net.minecraft.SharedConstants;
import net.minecraft.core.Registry;
import net.minecraft.core.RegistryAccess;
import net.minecraft.core.component.DataComponentType;
import net.minecraft.core.component.TypedDataComponent;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.nbt.CompoundTag;
import net.minecraft.nbt.NbtOps;
import net.minecraft.nbt.Tag;
import net.minecraft.nbt.TagParser;
import net.minecraft.network.RegistryFriendlyByteBuf;
import net.minecraft.resources.Identifier;
import net.minecraft.resources.RegistryDataLoader;
import net.minecraft.resources.RegistryOps;
import net.minecraft.server.Bootstrap;
import net.minecraft.server.packs.PackType;
import net.minecraft.server.packs.repository.ServerPacksSource;
import net.minecraft.server.packs.resources.MultiPackResourceManager;
import net.minecraft.tags.TagLoader;

/**
 * Parses each case of `crates/orewyn-edge/tests/components/cases.txt` with the component's
 * own codec and writes what vanilla saves and what it sends. Run by
 * `cargo xtask components-record`.
 */
public final class ComponentOracle {
    public static void main(String[] args) throws Exception {
        SharedConstants.tryDetectVersion();
        Bootstrap.bootStrap();
        Bootstrap.validate();
        RegistryAccess.Frozen access = registries();
        RegistryOps<Tag> ops = access.createSerializationContext(NbtOps.INSTANCE);
        StringBuilder out = new StringBuilder("# component, saved NBT, sent bytes: `cargo xtask components-record`\n");
        for (String line : Files.readAllLines(Path.of(args[0]))) {
            if (line.isBlank() || line.startsWith("#")) {
                continue;
            }
            String[] parts = line.split(" ", 2);
            String name = "minecraft:" + parts[0];
            DataComponentType<?> type = BuiltInRegistries.DATA_COMPONENT_TYPE.getValue(Identifier.parse(name));
            Tag input = TagParser.create(NbtOps.INSTANCE).parseFully(parts[1]);
            out.append(record(name, type, input, ops, access)).append('\n');
        }
        Files.writeString(Path.of(args[1]), out);
    }

    private static <T> String record(String name, DataComponentType<T> type, Tag input,
            RegistryOps<Tag> ops, RegistryAccess access) {
        T value = type.codecOrThrow().parse(ops, input).getOrThrow(e -> new IllegalStateException(name + ": " + e));
        CompoundTag saved = new CompoundTag();
        saved.put(name, type.codecOrThrow().encodeStart(ops, value).getOrThrow());
        RegistryFriendlyByteBuf nbt = new RegistryFriendlyByteBuf(Unpooled.buffer(), access);
        nbt.writeNbt(saved);
        RegistryFriendlyByteBuf sent = new RegistryFriendlyByteBuf(Unpooled.buffer(), access);
        TypedDataComponent.STREAM_CODEC.encode(sent, TypedDataComponent.createUnchecked(type, value));
        return name + " " + hex(nbt) + " " + hex(sent);
    }

    private static String hex(RegistryFriendlyByteBuf buffer) {
        byte[] bytes = new byte[buffer.readableBytes()];
        buffer.readBytes(bytes);
        return HexFormat.of().formatHex(bytes);
    }

    /** The registries as a server of the vanilla pack has them, with tags and item defaults. */
    private static RegistryAccess.Frozen registries() {
        var resources = new MultiPackResourceManager(PackType.SERVER_DATA,
                List.of(ServerPacksSource.createVanillaPackSource().fullResources()));
        RegistryAccess.Frozen builtin = RegistryAccess.fromRegistryOfRegistries(BuiltInRegistries.REGISTRY);
        var tags = TagLoader.loadTagsForExistingRegistries(resources, builtin);
        var lookups = TagLoader.buildUpdatedLookups(builtin, tags);
        var loaded = new ArrayList<Registry<?>>();
        var data = RegistryDataLoader.load(resources, lookups, RegistryDataLoader.WORLD_REGISTRIES, Runnable::run).join();
        tags.forEach(Registry.PendingTags::apply);
        builtin.registries().forEach(e -> loaded.add(e.value()));
        data.registries().forEach(e -> loaded.add(e.value()));
        RegistryAccess.Frozen all = new RegistryAccess.ImmutableRegistryAccess(loaded).freeze();
        BuiltInRegistries.DATA_COMPONENT_INITIALIZERS.build(all).forEach(pending -> pending.apply());
        return all;
    }
}
