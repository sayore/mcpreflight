import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import org.objectweb.asm.ClassReader;
import org.objectweb.asm.ClassVisitor;
import org.objectweb.asm.ClassWriter;
import org.objectweb.asm.Label;
import org.objectweb.asm.MethodVisitor;
import org.objectweb.asm.Opcodes;

public final class SophisticatedFluidConfigPatch {
    private static final String METHOD_NAME = "lambda$registerCapabilities$2";
    private static final String METHOD_DESC =
            "(Lnet/minecraft/world/item/ItemStack;Lnet/fabricmc/fabric/api/transfer/v1/context/ContainerItemContext;)"
                    + "Lnet/fabricmc/fabric/api/transfer/v1/storage/Storage;";

    public static void main(String[] args) throws IOException {
        if (args.length != 2) {
            System.err.println("Usage: SophisticatedFluidConfigPatch <in-ModItems.class> <out-ModItems.class>");
            System.exit(2);
        }
        byte[] input = Files.readAllBytes(Path.of(args[0]));
        byte[] patched = transform(input);
        Files.write(Path.of(args[1]), patched);
    }

    private static byte[] transform(byte[] input) {
        ClassReader cr = new ClassReader(input);
        ClassWriter cw = new ClassWriter(0);
        int[] replaced = new int[1];
        ClassVisitor cv = new ClassVisitor(Opcodes.ASM9, cw) {
            @Override
            public MethodVisitor visitMethod(
                    int access, String name, String descriptor, String signature, String[] exceptions) {
                MethodVisitor mv = super.visitMethod(access, name, descriptor, signature, exceptions);
                if (METHOD_NAME.equals(name) && METHOD_DESC.equals(descriptor)) {
                    replaced[0]++;
                    return new MethodVisitor(Opcodes.ASM9, mv) {
                        @Override
                        public void visitCode() {
                            super.visitCode();
                            Label loadedLabel = new Label();
                            // if (!Config.SERVER_SPEC.isLoaded()) return null;
                            super.visitFieldInsn(
                                    Opcodes.GETSTATIC,
                                    "net/p3pp3rf1y/sophisticatedbackpacks/Config",
                                    "SERVER_SPEC",
                                    "Lnet/neoforged/neoforge/common/ModConfigSpec;");
                            super.visitMethodInsn(
                                    Opcodes.INVOKEVIRTUAL,
                                    "net/neoforged/neoforge/common/ModConfigSpec",
                                    "isLoaded",
                                    "()Z",
                                    false);
                            super.visitJumpInsn(Opcodes.IFNE, loadedLabel);
                            super.visitInsn(Opcodes.ACONST_NULL);
                            super.visitInsn(Opcodes.ARETURN);
                            super.visitLabel(loadedLabel);
                            super.visitFrame(Opcodes.F_SAME, 0, null, 0, null);
                        }
                    };
                }
                return mv;
            }
        };
        cr.accept(cv, 0);
        if (replaced[0] != 1) {
            throw new IllegalStateException("Expected exactly 1 " + METHOD_NAME + ", found " + replaced[0]);
        }
        return cw.toByteArray();
    }
}
