import java.io.IOException;
import java.io.PrintStream;
import java.io.UncheckedIOException;
import java.lang.classfile.ClassFile;
import java.lang.classfile.ClassHierarchyResolver;
import java.lang.classfile.ClassTransform;
import java.lang.classfile.CodeBuilder;
import java.lang.classfile.CodeElement;
import java.lang.classfile.CodeTransform;
import java.lang.classfile.instruction.ReturnInstruction;
import java.lang.constant.ClassDesc;
import java.lang.constant.ConstantDescs;
import java.lang.constant.MethodTypeDesc;
import java.lang.instrument.ClassFileTransformer;
import java.lang.instrument.Instrumentation;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.security.ProtectionDomain;

/**
 * A Java agent that writes the order in which the vanilla server decorates chunks: it wraps
 * {@code ChunkGenerator.applyBiomeDecoration} and writes one line {@code dimension x z} for each
 * call into the file of the agent argument. A call that starts while another one runs writes a
 * line {@code overlap}: then the order is not total and a replay cannot reproduce it.
 *
 * <p>Built into a jar on the boot class path by {@code cargo xtask reference-chunks}, so that the
 * server's own class loader sees it.
 */
public final class DecorationOrderAgent {
    private static final String TARGET = "net/minecraft/world/level/chunk/ChunkGenerator";
    private static final String METHOD = "applyBiomeDecoration";

    private static PrintStream out;
    private static int running;

    private DecorationOrderAgent() {}

    public static void premain(String file, Instrumentation instrumentation) throws IOException {
        out = new PrintStream(Files.newOutputStream(Path.of(file)), true, StandardCharsets.UTF_8);
        instrumentation.addTransformer(new ClassFileTransformer() {
            @Override
            public byte[] transform(ClassLoader loader, String name, Class<?> redefined,
                    ProtectionDomain domain, byte[] bytes) {
                if (!TARGET.equals(name)) {
                    return null;
                }
                try {
                    return instrument(loader, bytes);
                } catch (RuntimeException e) {
                    // The JVM swallows a transformer's exception; an empty order file fails the
                    // recorder, and this line says why.
                    e.printStackTrace();
                    return null;
                }
            }
        });
    }

    private static byte[] instrument(ClassLoader loader, byte[] bytes) {
        ClassFile classFile = ClassFile.of(ClassFile.ClassHierarchyResolverOption.of(
                ClassHierarchyResolver.ofResourceParsing(loader)));
        ClassDesc agent = ClassDesc.of("DecorationOrderAgent");
        CodeTransform hooks = new CodeTransform() {
            @Override
            public void atStart(CodeBuilder code) {
                code.aload(1).aload(2).invokestatic(agent, "begin", MethodTypeDesc.of(
                        ConstantDescs.CD_void, ConstantDescs.CD_Object, ConstantDescs.CD_Object));
            }

            @Override
            public void accept(CodeBuilder code, CodeElement element) {
                if (element instanceof ReturnInstruction) {
                    code.invokestatic(agent, "end", MethodTypeDesc.of(ConstantDescs.CD_void));
                }
                code.with(element);
            }
        };
        return classFile.transformClass(classFile.parse(bytes), ClassTransform.transformingMethodBodies(
                method -> method.methodName().equalsString(METHOD), hooks));
    }

    /** Called at the start of a decoration with its {@code WorldGenLevel} and {@code ChunkAccess}. */
    public static synchronized void begin(Object level, Object chunk) {
        if (running++ > 0) {
            out.println("overlap");
        }
        Object server = call(level, "getLevel");
        Object dimension = call(call(server, "dimension"), "identifier");
        Object pos = call(chunk, "getPos");
        out.println(dimension + " " + call(pos, "x") + " " + call(pos, "z"));
    }

    /** Called before the decoration returns. */
    public static synchronized void end() {
        running--;
    }

    private static Object call(Object target, String method) {
        try {
            return target.getClass().getMethod(method).invoke(target);
        } catch (ReflectiveOperationException e) {
            throw new IllegalStateException(e);
        }
    }

    static {
        // Fails loudly when the output cannot be written, rather than losing the order.
        Runtime.getRuntime().addShutdownHook(new Thread(() -> {
            if (out != null && out.checkError()) {
                throw new UncheckedIOException(new IOException("the decoration order was not written"));
            }
        }));
    }
}
