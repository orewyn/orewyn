// A Java agent for `cargo xtask client-check` and `cargo xtask screenshot`: it runs inside the real Minecraft client, takes one
// command a line from the task over a local socket, runs it on the client thread and answers with
// one line, `ok <text>` or `err <reason>`. It changes no class: it presses the client's own key
// mappings and calls what its screens call. Compiled against the client jar, never shipped.

import com.mojang.blaze3d.platform.InputConstants;
import io.netty.channel.ChannelHandlerContext;
import io.netty.channel.ChannelInboundHandlerAdapter;
import java.io.BufferedReader;
import java.io.File;
import java.io.InputStreamReader;
import java.io.PrintStream;
import java.net.Socket;
import java.nio.charset.StandardCharsets;
import java.util.Locale;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicInteger;
import net.minecraft.client.KeyMapping;
import net.minecraft.client.Minecraft;
import net.minecraft.client.Options;
import net.minecraft.client.Screenshot;
import net.minecraft.client.gui.screens.DisconnectedScreen;
import net.minecraft.client.player.KeyboardInput;
import net.minecraft.commands.arguments.EntityAnchorArgument;
import net.minecraft.core.BlockPos;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.network.DisconnectionDetails;
import net.minecraft.network.protocol.game.ClientboundPlayerPositionPacket;
import net.minecraft.world.inventory.ContainerInput;
import net.minecraft.world.item.ItemStack;
import net.minecraft.world.level.levelgen.Heightmap;
import net.minecraft.world.phys.Vec3;

public final class ClientDriver {
    /** Position packets from the instance: the join, a teleport, or a refused move. */
    private static final AtomicInteger MOVES_BY_SERVER = new AtomicInteger();
    private static Object watched;

    public static void premain(String port) {
        Thread thread = new Thread(() -> serve(Integer.parseInt(port)), "client-check");
        thread.setDaemon(true);
        thread.start();
    }

    private static void serve(int port) {
        try (Socket socket = new Socket("127.0.0.1", port);
                var in = new BufferedReader(new InputStreamReader(socket.getInputStream(), StandardCharsets.UTF_8));
                var out = new PrintStream(socket.getOutputStream(), true, StandardCharsets.UTF_8)) {
            for (String line = in.readLine(); line != null; line = in.readLine()) {
                out.println(answer(line));
            }
        } catch (Exception error) {
            error.printStackTrace();
        }
    }

    private static String answer(String line) {
        try {
            Minecraft client = Minecraft.getInstance();
            if (client == null) {
                return "err starting";
            }
            CompletableFuture<String> reply = new CompletableFuture<>();
            client.execute(() -> {
                try {
                    run(client, line, reply);
                } catch (Throwable error) {
                    reply.completeExceptionally(error);
                }
            });
            return "ok " + reply.get(60, TimeUnit.SECONDS).replace('\n', ' ');
        } catch (Exception error) {
            return "err " + String.valueOf(error.getCause() == null ? error : error.getCause()).replace('\n', ' ');
        }
    }

    private static void run(Minecraft client, String line, CompletableFuture<String> reply) throws Exception {
        String[] word = line.split(" ", 2);
        String rest = word.length > 1 ? word[1] : "";
        String[] args = rest.split(" ");
        if (word[0].equals("quit")) {
            client.stop();
            reply.complete("");
            return;
        }
        if (word[0].equals("status")) {
            reply.complete(status(client));
            return;
        }
        var player = client.player;
        if (player == null || client.level == null) {
            throw new IllegalStateException("not in a world");
        }
        watch(player.connection.getConnection());
        switch (word[0]) {
            case "look" -> {
                player.setYRot(Float.parseFloat(args[0]));
                player.setXRot(Float.parseFloat(args[1]));
            }
            case "hold" -> mapping(client, args[0]).setDown(true);
            case "release" -> mapping(client, args[0]).setDown(false);
            case "press" -> {
                script(client).press(args[0].equals("none") ? null : mapping(client, args[0]), args[1], reply);
                return;
            }
            case "tap" -> KeyMapping.click(bound(mapping(client, args[0])));
            case "aim" -> player.lookAt(EntityAnchorArgument.Anchor.EYES,
                    new Vec3(Double.parseDouble(args[0]), Double.parseDouble(args[1]), Double.parseDouble(args[2])));
            case "select" -> player.getInventory().setSelectedSlot(Integer.parseInt(args[0]));
            case "chat" -> player.connection.sendChat(rest);
            case "command" -> player.connection.sendCommand(rest);
            case "click" -> client.gameMode.handleContainerInput(player.containerMenu.containerId,
                    Integer.parseInt(args[0]), Integer.parseInt(args[1]), ContainerInput.valueOf(args[2]), player);
            case "close" -> {
                player.closeContainer();
                client.gui.setScreen(null);
            }
            case "hidehud" -> {
                if (!client.gui.hud.isHidden()) {
                    client.gui.hud.toggle();
                }
            }
            case "screenshot" -> {
                Screenshot.takeScreenshot(client.gameRenderer.mainRenderTarget(), image -> {
                    try (image) {
                        image.writeToFile(new File(rest).toPath());
                        reply.complete("");
                    } catch (Exception error) {
                        reply.completeExceptionally(error);
                    }
                });
                return;
            }
            default -> {
                reply.complete(query(client, word[0], args));
                return;
            }
        }
        reply.complete("");
    }

    /** `joined`, `disconnected <reason>` or `connecting`. */
    private static String status(Minecraft client) throws Exception {
        if (client.gui.screen() instanceof DisconnectedScreen screen) {
            var field = DisconnectedScreen.class.getDeclaredField("details");
            field.setAccessible(true);
            return "disconnected " + ((DisconnectionDetails) field.get(screen)).reason().getString();
        }
        return client.player != null && client.level != null ? "joined" : "connecting";
    }

    /** The player's keyboard, which also works through a script of key presses, one each tick. */
    private static final class Script extends KeyboardInput {
        private KeyMapping key;
        private String pattern = "";
        private int at;
        private CompletableFuture<String> done;

        Script(Options options) {
            super(options);
        }

        /** Holds `key` down on the ticks that `pattern` marks with 1, then answers. */
        void press(KeyMapping key, String pattern, CompletableFuture<String> done) {
            this.key = key;
            this.pattern = pattern;
            this.at = 0;
            this.done = done;
        }

        @Override
        public void tick() {
            if (at < pattern.length()) {
                if (key != null) {
                    key.setDown(pattern.charAt(at) == '1');
                }
                at++;
            } else if (done != null) {
                if (key != null) {
                    key.setDown(false);
                }
                done.complete("");
                done = null;
            }
            super.tick();
        }
    }

    /** The script of the player, installed in place of the keyboard after each join and respawn. */
    private static Script script(Minecraft client) {
        if (!(client.player.input instanceof Script)) {
            client.player.input = new Script(client.options);
        }
        return (Script) client.player.input;
    }

    /** The commands that only read. */
    private static String query(Minecraft client, String name, String[] args) {
        var player = client.player;
        var level = client.level;
        return switch (name) {
            case "pos" -> String.format(Locale.ROOT, "%.4f %.4f %.4f", player.getX(), player.getY(), player.getZ());
            case "flags" -> "ground=" + player.onGround() + " water=" + player.isInWater()
                    + " climbing=" + player.onClimbable() + " gliding=" + player.isFallFlying()
                    + " flying=" + player.getAbilities().flying;
            case "corrections" -> String.valueOf(MOVES_BY_SERVER.get());
            case "screen" -> client.gui.screen() == null ? "none" : client.gui.screen().getClass().getSimpleName();
            case "loaded" -> String.valueOf(level.hasChunk(player.chunkPosition().x(), player.chunkPosition().z())
                    && client.gui.overlay() == null && client.gui.screen() == null);
            // The chunks the client holds, and whether it has built every section it can see.
            case "chunks" -> level.getChunkSource().getLoadedChunksCount() + " "
                    + client.levelRenderer.hasRenderedAllSections();
            case "clock" -> String.valueOf(level.getOverworldClockTime());
            case "block" -> blockName(client, pos(args));
            case "slot" -> item(player.containerMenu.getSlot(Integer.parseInt(args[0])).getItem());
            case "slots" -> String.valueOf(player.containerMenu.slots.size());
            case "carried" -> item(player.containerMenu.getCarried());
            case "find" -> find(client, args[0], Integer.parseInt(args[1]));
            case "flat" -> flat(client, Integer.parseInt(args[0]));
            default -> throw new IllegalArgumentException("unknown command " + name);
        };
    }

    private static BlockPos pos(String[] args) {
        return new BlockPos(Integer.parseInt(args[0]), Integer.parseInt(args[1]), Integer.parseInt(args[2]));
    }

    private static String blockName(Minecraft client, BlockPos pos) {
        return BuiltInRegistries.BLOCK.getKey(client.level.getBlockState(pos).getBlock()).getPath();
    }

    private static String item(ItemStack stack) {
        return stack.isEmpty() ? "empty 0"
                : BuiltInRegistries.ITEM.getKey(stack.getItem()).getPath() + " " + stack.getCount();
    }

    /** The nearest water surface or block of one name within `radius`, or `none`. */
    private static String find(Minecraft client, String name, int radius) {
        BlockPos center = client.player.blockPosition();
        BlockPos best = null;
        for (BlockPos at : BlockPos.betweenClosed(center.offset(-radius, -24, -radius), center.offset(radius, 24, radius))) {
            if (blockName(client, at).equals(name) && blockName(client, at.above()).equals("air")
                    && blockName(client, at.below()).equals(name)
                    && (best == null || at.distSqr(center) < best.distSqr(center))) {
                best = at.immutable();
            }
        }
        return best == null ? "none" : best.getX() + " " + best.getY() + " " + best.getZ();
    }

    /** The ground block in the middle of the nearest flat, open 7 by 7 square, or `none`. */
    private static String flat(Minecraft client, int radius) {
        BlockPos center = client.player.blockPosition();
        BlockPos best = null;
        for (int x = -radius; x <= radius; x++) {
            for (int z = -radius; z <= radius; z++) {
                int y = client.level.getHeight(Heightmap.Types.MOTION_BLOCKING, center.getX() + x, center.getZ() + z);
                BlockPos ground = new BlockPos(center.getX() + x, y - 1, center.getZ() + z);
                if ((best == null || ground.distSqr(center) < best.distSqr(center)) && open(client, ground)) {
                    best = ground;
                }
            }
        }
        return best == null ? "none" : best.getX() + " " + best.getY() + " " + best.getZ();
    }

    private static boolean open(Minecraft client, BlockPos ground) {
        for (BlockPos at : BlockPos.betweenClosed(ground.offset(-3, 0, -3), ground.offset(3, 0, 3))) {
            if (!client.level.getBlockState(at).isSolidRender()) {
                return false;
            }
            for (int up = 1; up <= 5; up++) {
                if (!client.level.getBlockState(at.above(up)).isAir()) {
                    return false;
                }
            }
        }
        return true;
    }

    private static KeyMapping mapping(Minecraft client, String field) throws Exception {
        return (KeyMapping) client.options.getClass().getField(field).get(client.options);
    }

    private static InputConstants.Key bound(KeyMapping mapping) throws Exception {
        var field = KeyMapping.class.getDeclaredField("key");
        field.setAccessible(true);
        return (InputConstants.Key) field.get(mapping);
    }

    /** Counts the position packets on this connection, from the first command that sees it. */
    private static void watch(Object connection) throws Exception {
        if (connection == watched) {
            return;
        }
        var field = connection.getClass().getDeclaredField("channel");
        field.setAccessible(true);
        var channel = (io.netty.channel.Channel) field.get(connection);
        channel.pipeline().addBefore("packet_handler", "client-check", new ChannelInboundHandlerAdapter() {
            @Override
            public void channelRead(ChannelHandlerContext context, Object message) {
                if (message instanceof ClientboundPlayerPositionPacket) {
                    MOVES_BY_SERVER.incrementAndGet();
                }
                context.fireChannelRead(message);
            }
        });
        watched = connection;
    }
}
