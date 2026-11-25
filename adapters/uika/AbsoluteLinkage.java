package net.exoego.uika.cli;

import com.google.gson.Gson;
import com.google.gson.JsonObject;
import java.io.IOException;
import java.net.URI;
import java.nio.file.FileSystems;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;

/** Single-snapshot scope over Uika's original extractor, member tables and resolver. */
public final class AbsoluteLinkage {
    private static final Gson JSON = new Gson();
    private record Archive(String path, String artifact, String provider, boolean scan, List<String> mixinConfigs) {}
    private record Provider(String artifact, String id) {}
    private record Key(int owner, long member, RefKind kind, Boolean expectedStatic, Boolean instantiated, boolean special) {}
    private record Result(String cause, Provider provider) {}
    private record Request(Archive[] archives, String differential, Map<String, Provider> aliases) {}

    public static void main(String[] args) throws IOException {
        Request request = JSON.fromJson(Files.readString(Path.of(args[0])), Request.class);
        List<String> warnings = new ArrayList<>();
        var owners = new java.util.HashMap<Integer, Provider>();
        ApiIndex index = index(request.archives(), warnings, owners);
        Scope scope = new Scope(index);
        List<String> mods = new ArrayList<>();
        var semantics = new ReferenceSemantics();
        Map<String, Provider> artifacts = new TreeMap<>(request.aliases());
        for (Archive a : request.archives()) {
            artifacts.put(a.path(), new Provider(a.artifact(), a.provider()));
            if (a.scan()) {
                mods.add(a.path());
                semantics.addMixins(a.path(),a.artifact(),a.mixinConfigs(),warnings);
            }
        }
        Scan.Result scan = Scan.scanTargetPaths(mods, null, new MemberProbe(new long[0]), false);
        warnings.addAll(scan.warnings);
        Map<Key, Result> outcomes = new java.util.HashMap<>();
        long checks = 0;
        long unresolved = 0;
        long polymorphic = 0;
        try (var out = Files.newBufferedWriter(Path.of(args[1]))) {
            IntArena records = scan.records;
            for (int at=0; at<records.size();) {
                String source = Intern.str(records.get(at));
                String sourceClass = Intern.str(records.get(at+1));
                int count = records.get(at+2);
                at += 3;
                for (int i=0; i<count; i++, at+=4) {
                    SymbolRef ref = SymbolRef.unpack(records.get(at), records.get(at+1),
                        records.get(at+2), records.get(at+3));
                    Result result = outcomes.computeIfAbsent(key(ref,SymbolRef.specialOf(records.get(at))), k -> assess(scope, owners, k));
                    checks++;
                    if (result.cause().equals("RESOLVES_SIGNATURE_POLYMORPHIC")) {
                        polymorphic++;
                    } else if (!result.cause().equals("RESOLVES_IN_SCOPE")) {
                        unresolved++;
                        emit(out, "absolute", artifacts.get(source), sourceClass, ref, result, semantics, source);
                    }
                }
            }
            if (request.differential() != null) {
                try (var input = Files.lines(Path.of(request.differential()))) {
                    var iterator = input.iterator();
                    while (iterator.hasNext()) {
                        JsonObject row = JSON.fromJson(iterator.next(), JsonObject.class);
                        if (!"unknown".equals(row.get("verdict").getAsString())) continue;
                        JsonObject r = row.getAsJsonObject("reference");
                        RefKind kind = switch (r.get("kind").getAsString()) {
                            case "field" -> RefKind.FIELD;
                            case "method" -> RefKind.METHOD;
                            case "interface_method", "interface-method", "interface method" -> RefKind.INTERFACE_METHOD;
                            default -> RefKind.CLASS;
                        };
                        int owner = Intern.intern(r.get("owner").getAsString());
                        JsonObject member = r.getAsJsonObject("member");
                        long key = member == null ? MemberKey.NONE : MemberKey.of(
                            Intern.intern(member.get("name").getAsString()),
                            Intern.intern(member.get("descriptor").getAsString()));
                        SymbolRef ref = new SymbolRef(kind, owner, key,
                            r.has("expected_static") ? r.get("expected_static").getAsBoolean() : null, null,
                            r.has("instantiated") ? r.get("instantiated").getAsBoolean() : null);
                        String source = row.get("source").getAsString();
                        emit(out, "differential_open", artifacts.get(source),
                            row.get("source_class").getAsString(), ref, assess(scope, owners, key(ref,true)), semantics, source);
                    }
                }
            }
            write(out, Map.of("type","summary","classes",scan.scannedClasses,"checks",checks,
                "unresolved",unresolved,"provider_classes",owners.size(),"warnings",warnings,"signature_polymorphic",polymorphic));
        }
    }

    private static ApiIndex index(Archive[] archives, List<String> warnings, Map<Integer, Provider> owners) throws IOException {
        ApiIndex index = new ApiIndex();
        // The executing Java image is supplied by the selected Prism configuration. Reading
        // jrt files avoids loading classes or using a signature-only ct.sym approximation.
        Path modules = FileSystems.getFileSystem(URI.create("jrt:/")).getPath("/modules");
        var parser = new ClassParser();
        Scratch scratch = Scratch.current();
        try (var files = Files.walk(modules)) {
            for (Path path : files.filter(p -> p.toString().endsWith(".class")
                    && !p.getFileName().toString().equals("module-info.class")).sorted().toList()) {
                try {
                    byte[] bytes = Files.readAllBytes(path);
                    parser.parse(bytes, bytes.length);
                    add(index, owners, Extract.extractApi(parser, scratch),
                        new Provider("jrt:/" + path.getName(1), "jdk"));
                } catch (ClassParser.FormatException error) {
                    warnings.add(path + ": " + error.getMessage());
                }
            }
        }
        for (Archive archive : archives) {
            Provider provider = new Provider(archive.artifact(), archive.provider());
            for (ClassApi api : Extract.loadApis(List.of(archive.path()), warnings)) {
                add(index, owners, api, provider);
            }
        }
        return index;
    }

    private static void add(ApiIndex index, Map<Integer, Provider> owners, ClassApi api, Provider provider) {
        if (owners.putIfAbsent(api.name, provider) == null) index.insertIfAbsent(api);
    }

    private static Key key(SymbolRef r, boolean special) {
        return new Key(r.owner(), r.member(), r.kind(), r.expectedStatic(), r.instantiated(), special);
    }

    private static Result assess(Scope scope, Map<Integer, Provider> owners, Key ref) {
        Provider provider = owners.get(ref.owner());
        if (provider == null) return new Result("MISSING_CLASS", null);
        int ownerAccess = scope.classAccess(ref.owner());
        if (ref.member() == MemberKey.NONE) {
            String cause = Boolean.TRUE.equals(ref.instantiated()) && (ownerAccess & (Acc.INTERFACE|Acc.ABSTRACT)) != 0
                ? "NON_INSTANTIABLE_OWNER" : "RESOLVES_IN_SCOPE";
            return new Result(cause, provider);
        }
        boolean field = ref.kind() == RefKind.FIELD;
        if (!field && ((ownerAccess & Acc.INTERFACE) != 0) != (ref.kind() == RefKind.INTERFACE_METHOD)) {
            return new Result("OWNER_KIND_MISMATCH", provider);
        }
        long found = scope.resolveMember(ref.owner(), ref.member(), field ? Scope.MemberKind.FIELD : Scope.MemberKind.METHOD);
        if (found == Scope.UNKNOWN) return new Result("OPEN_SUPERTYPE", provider);
        if (found == Scope.NOT_FOUND) {
            String owner = Intern.str(ref.owner());
            if (!field && (owner.equals("java/lang/invoke/MethodHandle") || owner.equals("java/lang/invoke/VarHandle"))
                && polymorphicDeclaration(scope,ref)) {
                if (ref.kind()==RefKind.METHOD && Boolean.FALSE.equals(ref.expectedStatic()) && !ref.special()) {
                    try {
                        String descriptor = Intern.str(MemberKey.descriptor(ref.member()));
                        var method = org.objectweb.asm.Type.getMethodType(descriptor);
                        if (org.objectweb.asm.Type.getMethodDescriptor(method.getReturnType(),method.getArgumentTypes()).equals(descriptor)) {
                            return new Result("RESOLVES_SIGNATURE_POLYMORPHIC",provider);
                        }
                    } catch (IllegalArgumentException ignored) { /* malformed descriptor remains open */ }
                }
                return new Result("SIGNATURE_POLYMORPHIC_UNVERIFIED", provider);
            }
            return new Result(field ? "MISSING_FIELD" : "MISSING_METHOD", provider);
        }
        if (ref.expectedStatic() != null && ref.expectedStatic() != ((Scope.foundAccess(found) & Acc.STATIC) != 0)) {
            return new Result("STATIC_INSTANCE_MISMATCH", provider);
        }
        return new Result("RESOLVES_IN_SCOPE", provider);
    }

    private static boolean polymorphicDeclaration(Scope scope, Key ref) {
        ApiIndex index = scope.layerOf(ref.owner());
        int entry = index.entry(ref.owner());
        for (int i=0;i<index.methodCount(entry);i++) {
            long key = index.methodKeyAt(entry,i);
            int access = index.methodAccessAt(entry,i);
            if (MemberKey.name(key) == MemberKey.name(ref.member())
                && (access & (0x0100 | 0x0080 | Acc.STATIC)) == (0x0100 | 0x0080)
                && Intern.str(MemberKey.descriptor(key)).startsWith("([Ljava/lang/Object;)")) return true;
        }
        return false;
    }

    private static void emit(java.io.Writer out, String type, Provider source, String sourceClass, SymbolRef ref,
                             Result result, ReferenceSemantics semantics, String sourcePath) throws IOException {
        var row = new TreeMap<String,Object>();
        row.put("type",type);
        row.put("source",source);
        row.put("source_class",sourceClass);
        row.put("owner",Intern.str(ref.owner()));
        row.put("kind",ref.kind().name());
        row.put("cause",result.cause());
        row.put("provider",result.provider());
        if (ref.hasMember()) {
            row.put("member",Intern.str(MemberKey.name(ref.member())));
            row.put("descriptor",Intern.str(MemberKey.descriptor(ref.member())));
        }
        if (ref.expectedStatic() != null) row.put("expected_static",ref.expectedStatic());
        if (source != null && java.nio.file.Files.isRegularFile(Path.of(sourcePath))) {
            row.put("semantics",semantics.describe(sourcePath,sourceClass,Intern.str(ref.owner()),
                ref.hasMember()?Intern.str(MemberKey.name(ref.member())):null,
                ref.hasMember()?Intern.str(MemberKey.descriptor(ref.member())):null,ref.kind().name()));
        }
        write(out,row);
    }

    private static void write(java.io.Writer out, Object row) throws IOException {
        out.write(JSON.toJson(row));
        out.write('\n');
    }
}
