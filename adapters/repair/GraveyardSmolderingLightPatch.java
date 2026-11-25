import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import org.objectweb.asm.ClassReader;
import org.objectweb.asm.ClassVisitor;
import org.objectweb.asm.ClassWriter;
import org.objectweb.asm.Label;
import org.objectweb.asm.MethodVisitor;
import org.objectweb.asm.Opcodes;

public final class GraveyardSmolderingLightPatch {
    private static final String SMOLDERING_WOOD = "com/lion/graveyard/blocks/SmolderingWood";
    private static final String LIGHT_DESC = "(Lnet/minecraft/world/level/block/state/BlockState;)I";

    public static void main(String[] args) throws IOException {
        if (args.length != 2) {
            System.err.println("Usage: GraveyardSmolderingLightPatch <in-SmolderingWood.class> <out-SmolderingWood.class>");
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
                if ("light".equals(name) && LIGHT_DESC.equals(descriptor)
                        && (access & Opcodes.ACC_STATIC) != 0) {
                    replaced[0]++;
                    MethodVisitor mv = super.visitMethod(access, name, descriptor, signature, exceptions);
                    Label falseLabel = new Label();
                    Label endLabel = new Label();
                    mv.visitCode();
                    // return state.getOptionalValue(SMOLDERING).orElse(false) ? 3 : 0;
                    mv.visitVarInsn(Opcodes.ALOAD, 0);
                    mv.visitFieldInsn(
                            Opcodes.GETSTATIC,
                            SMOLDERING_WOOD,
                            "SMOLDERING",
                            "Lnet/minecraft/world/level/block/state/properties/BooleanProperty;");
                    mv.visitMethodInsn(
                            Opcodes.INVOKEVIRTUAL,
                            "net/minecraft/world/level/block/state/BlockState",
                            "getOptionalValue",
                            "(Lnet/minecraft/world/level/block/state/properties/Property;)Ljava/util/Optional;",
                            false);
                    mv.visitFieldInsn(Opcodes.GETSTATIC, "java/lang/Boolean", "FALSE", "Ljava/lang/Boolean;");
                    mv.visitMethodInsn(
                            Opcodes.INVOKEVIRTUAL,
                            "java/util/Optional",
                            "orElse",
                            "(Ljava/lang/Object;)Ljava/lang/Object;",
                            false);
                    mv.visitTypeInsn(Opcodes.CHECKCAST, "java/lang/Boolean");
                    mv.visitMethodInsn(Opcodes.INVOKEVIRTUAL, "java/lang/Boolean", "booleanValue", "()Z", false);
                    mv.visitJumpInsn(Opcodes.IFEQ, falseLabel);
                    mv.visitInsn(Opcodes.ICONST_3);
                    mv.visitJumpInsn(Opcodes.GOTO, endLabel);
                    mv.visitLabel(falseLabel);
                    mv.visitFrame(Opcodes.F_SAME, 0, null, 0, null);
                    mv.visitInsn(Opcodes.ICONST_0);
                    mv.visitLabel(endLabel);
                    mv.visitFrame(Opcodes.F_SAME1, 0, null, 1, new Object[] { Opcodes.INTEGER });
                    mv.visitInsn(Opcodes.IRETURN);
                    mv.visitMaxs(2, 1);
                    mv.visitEnd();
                    return null;
                }
                return super.visitMethod(access, name, descriptor, signature, exceptions);
            }
        };
        cr.accept(cv, 0);
        if (replaced[0] != 1) {
            throw new IllegalStateException("Expected exactly 1 SmolderingWood.light method, found " + replaced[0]);
        }
        return cw.toByteArray();
    }
}
