import com.google.gson.Gson;
import com.google.gson.JsonObject;
import net.fabricmc.api.EnvType;
import net.fabricmc.loader.impl.FabricLoaderImpl;
import net.fabricmc.loader.impl.discovery.DirectoryModCandidateFinder;
import net.fabricmc.loader.impl.discovery.ModCandidateImpl;
import net.fabricmc.loader.impl.discovery.ModDiscoverer;
import net.fabricmc.loader.impl.discovery.ModResolutionException;
import net.fabricmc.loader.impl.discovery.ModResolver;
import net.fabricmc.loader.impl.game.GameProvider;
import net.fabricmc.loader.impl.launch.FabricLauncher;
import net.fabricmc.loader.impl.launch.FabricLauncherBase;
import net.fabricmc.loader.impl.lib.classtweaker.api.ClassTweaker;
import net.fabricmc.loader.impl.lib.classtweaker.api.ClassTweakerReader;
import net.fabricmc.loader.impl.lib.classtweaker.api.visitor.AccessWidenerVisitor;
import net.fabricmc.loader.impl.lib.classtweaker.api.visitor.ClassTweakerVisitor;
import net.fabricmc.loader.impl.metadata.BuiltinModMetadata;
import net.fabricmc.loader.impl.metadata.DependencyOverrides;
import net.fabricmc.loader.impl.metadata.VersionOverrides;
import org.objectweb.asm.ClassReader;
import org.objectweb.asm.ClassWriter;
import org.objectweb.asm.Opcodes;
import org.objectweb.asm.tree.ClassNode;
import java.lang.reflect.Proxy;
import java.nio.file.*;
import java.util.*;
import java.util.zip.*;

/** Calls the pinned Fabric implementation on archive bytes, with no launch or class loading. */
public final class FabricSnapshot {
    private static final EnvType SIDE = EnvType.CLIENT;
    private static final Gson JSON = new Gson();

    private record Provider(String id, String version, List<String> origins) {}
    private record View(String original, String effective, String artifact, String provider, List<String> mixinConfigs) {}
    private record Entrypoint(String mod, String stage, String adapter, String target,
                              boolean present, Boolean memberPresent) {}
    private record MethodTweak(String mod, String resource, String owner, String member,
                               String descriptor, String access, boolean transitive) {}

    public static void main(String[] args) throws Exception {
        Path requestFile = Path.of(args[0]);
        JsonObject request = JSON.fromJson(Files.readString(requestFile), JsonObject.class);
        Path result = Path.of(args[1]);
        Path scratch = result.getParent();
        Path game = Path.of(request.get("minecraft").getAsString());
        Path mods = Path.of(request.get("mods").getAsString());
        Path config = Path.of(request.get("config").getAsString());
        String version = request.get("version").getAsString();
        Path loaderPath = Path.of(FabricLoaderImpl.class.getProtectionDomain().getCodeSource().getLocation().toURI());

        FabricLauncher launcher = (FabricLauncher) Proxy.newProxyInstance(
            FabricSnapshot.class.getClassLoader(), new Class<?>[]{FabricLauncher.class},
            (proxy, method, values) -> switch (method.getName()) {
                case "getEnvironmentType" -> SIDE;
                case "isDevelopment" -> false;
                case "getClassPath" -> List.of();
                default -> throw new UnsupportedOperationException(method.getName());
            });
        FabricLauncherBase.setLauncher(launcher);

        GameProvider provider = (GameProvider) Proxy.newProxyInstance(
            FabricSnapshot.class.getClassLoader(), new Class<?>[]{GameProvider.class},
            (proxy, method, values) -> switch (method.getName()) {
                case "getLaunchDirectory" -> scratch;
                case "getBuiltinMods" -> List.of(new GameProvider.BuiltinMod(List.of(game),
                    new BuiltinModMetadata.Builder("minecraft", version).build()));
                default -> throw new UnsupportedOperationException(method.getName());
            });
        FabricLoaderImpl loader = FabricLoaderImpl.INSTANCE;
        loader.setGameProvider(provider);
        ModDiscoverer discovery = new ModDiscoverer(new VersionOverrides(), new DependencyOverrides(config));
        discovery.addCandidateFinder(new DirectoryModCandidateFinder(mods, false));
        Path builtinDirectory = Files.createDirectory(scratch.resolve("loader"));
        Files.createSymbolicLink(builtinDirectory.resolve(loaderPath.getFileName()), loaderPath);
        discovery.addCandidateFinder(new DirectoryModCandidateFinder(builtinDirectory, false));
        var wrongSide = new TreeMap<String, Set<ModCandidateImpl>>();
        var output = new LinkedHashMap<String, Object>();
        List<ModCandidateImpl> candidates;
        try {
            candidates = discovery.discoverMods(loader, wrongSide);
        } catch (ModResolutionException error) {
            output.put("discovery_error", error.getMessage());
            Files.writeString(result, JSON.toJson(output));
            return;
        }
        output.put("candidates", summarize(candidates, builtinDirectory, loaderPath));
        List<ModCandidateImpl> selected;
        try {
            selected = ModResolver.resolve(candidates, SIDE, wrongSide);
        } catch (ModResolutionException error) {
            output.put("resolution_error", error.getMessage());
            Files.writeString(result, JSON.toJson(output));
            return;
        }
        output.put("selected", summarize(selected, builtinDirectory, loaderPath));
        output.put("non_fabric_archives", discovery.getNonFabricMods().stream().map(Path::toString).sorted().toList());

        var tweaker = ClassTweaker.newInstance();
        var reader = ClassTweakerReader.create(tweaker);
        List<Path> archives = new ArrayList<>();
        archives.add(game);
        Map<Path, String> archiveIds = new LinkedHashMap<>();
        Map<Path, String> archiveNames = new LinkedHashMap<>();
        Map<Path, List<String>> archiveMixins = new LinkedHashMap<>();
        Map<String, Set<String>> optional = new TreeMap<>();
        archiveIds.put(game, "minecraft");
        archiveNames.put(game, game.toString());
        List<String> gaps = new ArrayList<>();
        List<String> directives = new ArrayList<>();
        List<MethodTweak> methodTweaks = new ArrayList<>();
        List<String> mixins = new ArrayList<>();
        Map<ModCandidateImpl, Path> paths = new LinkedHashMap<>();
        Path nested = Files.createDirectory(scratch.resolve("nested"));
        for (ModCandidateImpl mod : selected) {
            if (mod.isBuiltin()) {
                continue;
            }
            Path path = mod.hasPath() ? mod.getPaths().get(0) : mod.copyToDir(nested, false);
            paths.put(mod, path);
            archiveMixins.put(path, List.copyOf(mod.getMetadata().getMixinConfigs(SIDE)));
            archiveIds.put(path, mod.getId());
            archiveNames.put(path, String.join(" | ", origins(mod, Collections.newSetFromMap(new IdentityHashMap<>())))
                .replace(builtinDirectory.resolve(loaderPath.getFileName()).toString(), loaderPath.toString()));
            var soft = new TreeSet<String>();
            mod.getDependencies().stream().filter(d -> d.getKind().isPositive() && d.getKind().isSoft())
                .forEach(d -> soft.add(d.getModId()));
            if (!soft.isEmpty()) optional.put(mod.getId(), soft);
            if (!Files.isSameFile(path, loaderPath)) {
                archives.add(path);
            }
            for (String mixin : mod.getMetadata().getMixinConfigs(SIDE)) {
                mixins.add(mod.getId() + ":" + mixin);
            }
            String name = mod.getMetadata().getClassTweaker();
            if (name == null) {
                continue;
            }
            try (ZipFile jar = new ZipFile(path.toFile())) {
                var entry = jar.getEntry(name);
                if (entry == null) {
                    gaps.add(mod.getId() + ": missing class tweaker " + name);
                    continue;
                }
                byte[] bytes = jar.getInputStream(entry).readAllBytes();
                reader.read(bytes, "official");
                ClassTweakerReader.create(new ClassTweakerVisitor() {
                    @Override
                    public AccessWidenerVisitor visitAccessWidener(String owner) {
                        return new AccessWidenerVisitor() {
                            @Override
                            public void visitMethod(String member, String descriptor, AccessType type, boolean transitive) {
                                methodTweaks.add(new MethodTweak(mod.getId(), name, owner, member, descriptor,
                                    type.name(), transitive));
                            }
                        };
                    }
                }).read(bytes, "official");
                directives.add(mod.getId() + ":" + name);
            } catch (RuntimeException error) {
                gaps.add(mod.getId() + ": " + error.getMessage());
            }
        }

        NavigableSet<String> targetEntries = new TreeSet<>();
        for (String target : tweaker.getTargets()) {
            targetEntries.add(target.replace('.', '/') + ".class");
        }
        Set<String> foundTargets = new TreeSet<>();
        Set<String> classNames = new HashSet<>();
        Path effectiveDir = Files.createDirectory(scratch.resolve("effective"));
        List<View> views = new ArrayList<>();
        List<Map<String,Object>> methodFlags = new ArrayList<>();
        for (Path archive : archives) {
            try (ZipFile jar = new ZipFile(archive.toFile())) {
                var replacements = new TreeMap<String, byte[]>();
                for (String target : targetEntries) {
                    var entry = jar.getEntry(target);
                    if (entry == null) {
                        continue;
                    }
                    foundTargets.add(target);
                    var writer = new ClassWriter(0);
                    byte[] original = jar.getInputStream(entry).readAllBytes();
                    new ClassReader(original).accept(
                        tweaker.createClassVisitor(Opcodes.ASM9, writer,
                            (name, bytes) -> replacements.put(name.replace('.', '/') + ".class", bytes)), 0);
                    byte[] transformed = writer.toByteArray();
                    replacements.put(target, transformed);
                    captureMethodFlags(original, transformed, methodFlags);
                }
                jar.stream().map(ZipEntry::getName).filter(n -> n.endsWith(".class")).forEach(classNames::add);
                if (replacements.isEmpty()) {
                    views.add(new View(archive.toString(), archive.toString(), archiveNames.get(archive), archiveIds.get(archive),
                        archiveMixins.getOrDefault(archive,List.of())));
                    continue;
                }
                Path target = effectiveDir.resolve(views.size() + ".jar");
                try (var stream = new ZipOutputStream(Files.newOutputStream(target))) {
                    var entries = jar.entries();
                    while (entries.hasMoreElements()) {
                        var entry = entries.nextElement();
                        stream.putNextEntry(new ZipEntry(entry.getName()));
                        var replacement = replacements.remove(entry.getName());
                        if (replacement != null) {
                            stream.write(replacement);
                        } else {
                            try (var input = jar.getInputStream(entry)) {
                                input.transferTo(stream);
                            }
                        }
                        stream.closeEntry();
                    }
                    for (var entry : replacements.entrySet()) {
                        stream.putNextEntry(new ZipEntry(entry.getKey()));
                        stream.write(entry.getValue());
                        stream.closeEntry();
                        classNames.add(entry.getKey());
                    }
                }
                views.add(new View(archive.toString(), target.toString(), archiveNames.get(archive), archiveIds.get(archive),
                    archiveMixins.getOrDefault(archive,List.of())));
            }
        }
        targetEntries.removeAll(foundTargets);
        for (String target : targetEntries) {
            gaps.add("class tweaker target absent from selected archives: " + target);
        }
        List<Entrypoint> entries = new ArrayList<>();
        for (ModCandidateImpl mod : paths.keySet()) {
            var metadata = mod.getMetadata();
            for (String key : new TreeSet<>(metadata.getEntrypointKeys())) {
                for (var entry : metadata.getEntrypoints(key)) {
                    String value = entry.getValue();
                    String[] target = value.split("::", 2);
                    String owner = target[0].replace('.', '/') + ".class";
                    boolean present = classNames.contains(owner);
                    Boolean memberPresent = present && target.length == 2 && entry.getAdapter().equals("default")
                        ? declaredMember(views, owner, target[1]) : null;
                    entries.add(new Entrypoint(mod.getId(), key, entry.getAdapter(), value, present, memberPresent));
                }
            }
        }
        output.put("views", views);
        output.put("mixins", mixins.stream().sorted().toList());
        output.put("tweakers", directives.stream().sorted().toList());
        output.put("method_tweaks", methodTweaks);
        output.put("method_flags", methodFlags);
        output.put("optional_dependencies", optional);
        output.put("gaps", gaps.stream().sorted().toList());
        output.put("entrypoints", entries);
        Files.writeString(result, JSON.toJson(output));
    }

    private static void captureMethodFlags(byte[] original, byte[] effective, List<Map<String,Object>> changes) {
        var before = new ClassNode();
        var after = new ClassNode();
        new ClassReader(original).accept(before, ClassReader.SKIP_CODE);
        new ClassReader(effective).accept(after, ClassReader.SKIP_CODE);
        var flags = new HashMap<String,Integer>();
        before.methods.forEach(m -> flags.put(m.name+m.desc, m.access));
        for (var method : after.methods) {
            Integer old = flags.get(method.name+method.desc);
            if (old != null && old != method.access) {
                changes.add(Map.of("owner",before.name,"member",method.name,"descriptor",method.desc,
                    "original_access",old,"effective_access",method.access));
            }
        }
    }

    private static Boolean declaredMember(List<View> views, String name, String member) throws Exception {
        for (View view : views) {
            try (ZipFile jar = new ZipFile(view.effective())) {
                var entry = jar.getEntry(name);
                if (entry == null) {
                    continue;
                }
                var node = new ClassNode();
                new ClassReader(jar.getInputStream(entry).readAllBytes()).accept(node, ClassReader.SKIP_CODE);
                if (node.methods.stream().anyMatch(m -> m.name.equals(member))
                    || node.fields.stream().anyMatch(f -> f.name.equals(member))) {
                    return true;
                }
                // Field lookups may walk the hierarchy. Let dynamic adapters and unknown
                // superclass layouts stay unverified.
                return "java/lang/Object".equals(node.superName) && node.interfaces.isEmpty() ? false : null;
            }
        }
        return null;
    }

    private static List<Provider> summarize(Collection<ModCandidateImpl> candidates, Path builtinDirectory, Path loaderPath) {
        String stagedLoader = builtinDirectory.resolve(loaderPath.getFileName()).toString();
        return candidates.stream().map(mod -> new Provider(mod.getId(), mod.getVersion().getFriendlyString(),
            origins(mod, Collections.newSetFromMap(new IdentityHashMap<>())).stream()
                .map(origin -> origin.replace(stagedLoader, loaderPath.toString())).sorted().toList()))
            .sorted(Comparator.comparing(Provider::id).thenComparing(Provider::version)
                .thenComparing(p -> String.join("\n", p.origins()))).toList();
    }

    private static Set<String> origins(ModCandidateImpl mod, Set<ModCandidateImpl> stack) {
        if (!stack.add(mod)) {
            return Set.of();
        }
        Set<String> result = new TreeSet<>();
        if (mod.isRoot()) {
            mod.getOriginPaths().stream().map(Path::toString).forEach(result::add);
        } else {
            for (ModCandidateImpl parent : mod.getParentMods()) {
                for (String root : origins(parent, stack)) {
                    result.add(root + "!/" + mod.getLocalPath());
                }
            }
        }
        stack.remove(mod);
        return result;
    }
}
