import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import org.objectweb.asm.AnnotationVisitor;
import org.objectweb.asm.ClassReader;
import org.objectweb.asm.ClassVisitor;
import org.objectweb.asm.ClassWriter;
import org.objectweb.asm.MethodVisitor;
import org.objectweb.asm.Opcodes;
import org.objectweb.asm.Type;

public final class AerialHellInvokerPatch {
    private static final String SHADOW_TROLL =
            "fr/factionbedrock/aerialhell/Entity/Monster/Shadow/ShadowTrollEntity";
    private static final String INVOKER_INTERNAL =
            "fr/factionbedrock/aerialhell/Mixin/MobSunBurnInvoker";
    private static final String INVOKER_METHOD = "mcpreflight$invokeVanillaSunBurnTick";

    public static void main(String[] args) throws IOException {
        if (args.length != 3) {
            System.err.println("Usage: AerialHellInvokerPatch <in-ShadowTrollEntity.class> <out-ShadowTrollEntity.class> <out-MobSunBurnInvoker.class>");
            System.exit(2);
        }
        byte[] input = Files.readAllBytes(Path.of(args[0]));
        byte[] patched = transformShadowTroll(input);
        byte[] invoker = generateInvokerInterface();
        Files.write(Path.of(args[1]), patched);
        Files.write(Path.of(args[2]), invoker);
    }

    private static byte[] generateInvokerInterface() {
        ClassWriter cw = new ClassWriter(0);
        cw.visit(
                Opcodes.V25,
                Opcodes.ACC_PUBLIC | Opcodes.ACC_ABSTRACT | Opcodes.ACC_INTERFACE,
                INVOKER_INTERNAL,
                null,
                "java/lang/Object",
                null);
        // @org.spongepowered.asm.mixin.Mixin(Mob.class) has RetentionPolicy.CLASS (visible = false)
        AnnotationVisitor mixinAnn = cw.visitAnnotation("Lorg/spongepowered/asm/mixin/Mixin;", false);
        AnnotationVisitor valueArr = mixinAnn.visitArray("value");
        valueArr.visit(null, Type.getType("Lnet/minecraft/world/entity/Mob;"));
        valueArr.visitEnd();
        mixinAnn.visitEnd();

        MethodVisitor mv = cw.visitMethod(
                Opcodes.ACC_PUBLIC | Opcodes.ACC_ABSTRACT,
                INVOKER_METHOD,
                "()Z",
                null,
                null);
        // @org.spongepowered.asm.mixin.gen.Invoker("isSunBurnTick") has RetentionPolicy.RUNTIME (visible = true)
        AnnotationVisitor invokerAnn = mv.visitAnnotation("Lorg/spongepowered/asm/mixin/gen/Invoker;", true);
        invokerAnn.visit("value", "isSunBurnTick");
        invokerAnn.visitEnd();
        mv.visitEnd();

        cw.visitEnd();
        return cw.toByteArray();
    }

    private static byte[] transformShadowTroll(byte[] input) {
        ClassReader cr = new ClassReader(input);
        ClassWriter cw = new ClassWriter(0);
        int[] replaced = new int[1];
        ClassVisitor cv = new ClassVisitor(Opcodes.ASM9, cw) {
            @Override
            public MethodVisitor visitMethod(
                    int access, String name, String descriptor, String signature, String[] exceptions) {
                MethodVisitor mv = super.visitMethod(access, name, descriptor, signature, exceptions);
                return new MethodVisitor(Opcodes.ASM9, mv) {
                    @Override
                    public void visitMethodInsn(
                            int opcode, String owner, String mName, String mDesc, boolean isInterface) {
                        if ("isSunBurnTick".equals(mName) && "()Z".equals(mDesc)) {
                            if (!"aiStep".equals(name)
                                    || !"()V".equals(descriptor)
                                    || opcode != Opcodes.INVOKEVIRTUAL
                                    || !SHADOW_TROLL.equals(owner)
                                    || isInterface) {
                                throw new IllegalStateException(
                                        "Unexpected isSunBurnTick call site in " + name + descriptor
                                                + " opcode=" + opcode + " owner=" + owner);
                            }
                            super.visitTypeInsn(Opcodes.CHECKCAST, INVOKER_INTERNAL);
                            super.visitMethodInsn(
                                    Opcodes.INVOKEINTERFACE,
                                    INVOKER_INTERNAL,
                                    INVOKER_METHOD,
                                    "()Z",
                                    true);
                            replaced[0]++;
                            return;
                        }
                        super.visitMethodInsn(opcode, owner, mName, mDesc, isInterface);
                    }
                };
            }
        };
        cr.accept(cv, 0);
        if (replaced[0] != 1) {
            throw new IllegalStateException(
                    "Expected exactly 1 isSunBurnTick call site in ShadowTrollEntity.aiStep, found " + replaced[0]);
        }
        return cw.toByteArray();
    }
}
