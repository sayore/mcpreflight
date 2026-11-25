package net.exoego.uika.cli;

import com.google.gson.*;
import org.objectweb.asm.*;
import org.objectweb.asm.tree.*;
import org.objectweb.asm.tree.analysis.*;
import java.io.*;
import java.util.*;
import java.util.jar.JarFile;
import java.util.zip.ZipFile;

/** Annotates Uika records with concrete ASM sites. Symbol resolution stays in Uika. */
final class ReferenceSemantics {
    private static final String MIXIN = "Lorg/spongepowered/asm/mixin/Mixin;";
    private static final String SHADOW = "Lorg/spongepowered/asm/mixin/Shadow;";
    record Symbol(String owner, String name, String descriptor) {}
    record Site(String type, String method, String guard) {}
    record Supply(String archive, String mixin, String config, String condition, String kind) {}
    private final Map<String, List<Supply>> supplies = new TreeMap<>();
    private String lastSource = "", lastClass = "";
    private Map<Symbol, Set<Site>> lastSites = Map.of();

    Map<String,Object> describe(String path, String source, String owner, String name, String desc, String kind) throws IOException {
        if (!lastSource.equals(path) || !lastClass.equals(source)) {
            lastSource = path;
            lastClass = source;
            try (JarFile jar = new JarFile(new File(path), false, ZipFile.OPEN_READ, JarFile.runtimeVersion())) {
                ClassNode node = read(jar, source);
                lastSites = node == null ? Map.of() : sites(node);
            }
        }
        var symbol = new Symbol(owner,name,desc);
        var evidence = lastSites.getOrDefault(symbol,Set.of());
        var candidates = name == null ? List.<Supply>of() :
            supplies.getOrDefault(owner+"\t"+name+"\t"+desc+"\t"+(kind.equals("FIELD")?"FIELD":"METHOD"),List.of());
        var types = new TreeSet<String>();
        var guards = new TreeSet<String>();
        boolean guarded = !evidence.isEmpty();
        for (Site site : evidence) {
            types.add(site.type());
            if (site.guard() != null) guards.add(site.guard());
            else guarded = false;
        }
        if (types.isEmpty()) types.add("UNATTRIBUTED_CONSTANT_POOL");
        return Map.of("types",types,"sites",evidence,"guarded_at_all_attributed_sites",guarded,
            "guards",guards,"mixin_candidates",candidates);
    }

    void addMixins(String path, String artifact, List<String> configs, List<String> warnings) throws IOException {
        if (configs == null || configs.isEmpty()) return;
        try (JarFile jar = new JarFile(new File(path),false, ZipFile.OPEN_READ, JarFile.runtimeVersion())) {
            for (String name : configs) {
                var entry = jar.getJarEntry(name);
                if (entry == null) { warnings.add(artifact + ": mixin config absent " + name); continue; }
                try (var in = jar.getInputStream(entry)) {
                    var cfg = JsonParser.parseReader(new InputStreamReader(in,java.nio.charset.StandardCharsets.UTF_8)).getAsJsonObject();
                    String prefix = cfg.has("package") ? cfg.get("package").getAsString().replace('.','/')+"/" : "";
                    for (String side : List.of("mixins","client")) {
                        if (!cfg.has(side)) continue;
                        for (JsonElement value : cfg.getAsJsonArray(side)) {
                            ClassNode node = read(jar,prefix+value.getAsString().replace('.','/'));
                            if (node == null) continue;
                            var annotation = annotation(node.visibleAnnotations,node.invisibleAnnotations,MIXIN);
                            if (annotation == null || annotation.values == null) continue;
                            for (int i=0; i<annotation.values.size(); i+=2) {
                                if (!List.of("value","targets").contains(annotation.values.get(i))) continue;
                                if (!(annotation.values.get(i+1) instanceof List<?> targets)) continue;
                                for (Object target : targets) {
                                    String owner = target instanceof Type t ? t.getInternalName() : target.toString().replace('.','/');
                                    String condition = cfg.has("plugin") ? "PLUGIN_CONDITIONAL" : "DECLARED_CLIENT_OR_COMMON";
                                    for (MethodNode m : node.methods) {
                                        if (m.name.startsWith("<") || (m.access & Opcodes.ACC_ABSTRACT)!=0
                                            || annotation(m.visibleAnnotations,m.invisibleAnnotations,SHADOW)!=null) continue;
                                        if (annotation(m.visibleAnnotations,m.invisibleAnnotations,"Lorg/spongepowered/asm/mixin/Unique;")==null) continue;
                                        supply(owner,m.name,m.desc,new Supply(artifact,node.name,name,condition,"METHOD"));
                                    }
                                    for (FieldNode f : node.fields) {
                                        if (annotation(f.visibleAnnotations,f.invisibleAnnotations,SHADOW)!=null) continue;
                                        supply(owner,f.name,f.desc,new Supply(artifact,node.name,name,condition,"FIELD"));
                                    }
                                }
                            }
                        }
                    }
                } catch (RuntimeException error) {
                    warnings.add(artifact + ": semantic mixin catalog could not parse " + name);
                }
            }
        }
    }

    private void supply(String owner, String name, String desc, Supply candidate) {
        var list = supplies.computeIfAbsent(owner+"\t"+name+"\t"+desc+"\t"+candidate.kind(),k->new ArrayList<>());
        if (!list.contains(candidate)) list.add(candidate);
    }

    private static ClassNode read(JarFile jar,String name) throws IOException {
        var entry=jar.getJarEntry(name+".class");
        if (entry==null) return null;
        try (var input=jar.getInputStream(entry)) {
            var node=new ClassNode();
            new ClassReader(input).accept(node,ClassReader.SKIP_DEBUG|ClassReader.SKIP_FRAMES);
            return node;
        }
    }

    private static AnnotationNode annotation(List<AnnotationNode> a,List<AnnotationNode> b,String desc) {
        for (var list : Arrays.asList(a,b)) if (list!=null)
            for (var item : list) if (item.desc.equals(desc)) return item;
        return null;
    }

    private static Map<Symbol,Set<Site>> sites(ClassNode n) {
        var sites=new HashMap<Symbol,Set<Site>>();
        add(sites,n.superName,null,null,"INHERITANCE",null,null);
        n.interfaces.forEach(i -> add(sites,i,null,null,"INHERITANCE",null,null));
        annotations(sites,n.visibleAnnotations,null);
        annotations(sites,n.invisibleAnnotations,null);
        annotations(sites,n.visibleTypeAnnotations,null);
        annotations(sites,n.invisibleTypeAnnotations,null);
        for (FieldNode f:n.fields) {
            type(sites,Type.getType(f.desc),"FIELD_DESCRIPTOR",null,null);
            annotations(sites,f.visibleAnnotations,null);
            annotations(sites,f.invisibleAnnotations,null);
            annotations(sites,f.visibleTypeAnnotations,null);
            annotations(sites,f.invisibleTypeAnnotations,null);
        }
        for (MethodNode m:n.methods) {
            String method=m.name+m.desc;
            type(sites,Type.getMethodType(m.desc),"METHOD_DESCRIPTOR",method,null);
            annotations(sites,m.visibleAnnotations,method);
            annotations(sites,m.invisibleAnnotations,method);
            annotations(sites,m.visibleTypeAnnotations,method);
            annotations(sites,m.invisibleTypeAnnotations,method);
            if (m.visibleParameterAnnotations!=null)
                for (var parameters:m.visibleParameterAnnotations) annotations(sites,parameters,method);
            if (m.invisibleParameterAnnotations!=null)
                for (var parameters:m.invisibleParameterAnnotations) annotations(sites,parameters,method);
            constant(sites,m.annotationDefault,"ANNOTATION",method,null);
            var guards=guards(n.name,m);
            for(int i=0;i<m.instructions.size();i++) {
                AbstractInsnNode insn=m.instructions.get(i);
                String guard=guards.get(i);
                if (insn instanceof MethodInsnNode call) {
                    add(sites,call.owner,call.name,call.desc,"INSTRUCTION",method,guard);
                    type(sites,Type.getMethodType(call.desc),"METHOD_DESCRIPTOR",method,guard);
                } else if (insn instanceof FieldInsnNode field) {
                    add(sites,field.owner,field.name,field.desc,"INSTRUCTION",method,guard);
                    type(sites,Type.getType(field.desc),"FIELD_DESCRIPTOR",method,guard);
                } else if (insn instanceof TypeInsnNode target) {
                    if (target.desc.startsWith("[")) type(sites,Type.getType(target.desc),"INSTRUCTION",method,guard);
                    else add(sites,target.desc,null,null,"INSTRUCTION",method,guard);
                } else if (insn instanceof MultiANewArrayInsnNode target) {
                    type(sites,Type.getType(target.desc),"INSTRUCTION",method,guard);
                } else if (insn instanceof InvokeDynamicInsnNode call) {
                    type(sites,Type.getMethodType(call.desc),"METHOD_DESCRIPTOR",method,guard);
                    constant(sites,call.bsm,"BOOTSTRAP",method,guard);
                    for(Object arg:call.bsmArgs) constant(sites,arg,"BOOTSTRAP",method,guard);
                } else if (insn instanceof LdcInsnNode ldc) {
                    constant(sites,ldc.cst,"INSTRUCTION",method,guard);
                }
            }
        }
        return sites;
    }

    private static void annotations(Map<Symbol,Set<Site>> sites,List<? extends AnnotationNode> annotations,String method) {
        if(annotations==null) return;
        for(AnnotationNode ann:annotations) {
            type(sites,Type.getType(ann.desc),"ANNOTATION",method,null);
            if(ann.values!=null) for(int i=1;i<ann.values.size();i+=2) constant(sites,ann.values.get(i),"ANNOTATION",method,null);
        }
    }

    private static void constant(Map<Symbol,Set<Site>> sites,Object value,String context,String method,String guard) {
        if(value instanceof Type type) type(sites,type,context,method,guard);
        else if(value instanceof Handle handle) add(sites,handle.getOwner(),handle.getName(),handle.getDesc(),context,method,guard);
        else if(value instanceof ConstantDynamic dynamic) {
            constant(sites,dynamic.getBootstrapMethod(),"BOOTSTRAP",method,guard);
            type(sites,Type.getType(dynamic.getDescriptor()),"BOOTSTRAP",method,guard);
            for(int i=0;i<dynamic.getBootstrapMethodArgumentCount();i++) constant(sites,dynamic.getBootstrapMethodArgument(i),"BOOTSTRAP",method,guard);
        } else if(value instanceof List<?> list) list.forEach(item->constant(sites,item,context,method,guard));
        else if(value instanceof AnnotationNode ann) annotations(sites,List.of(ann),method);
        else if(value instanceof String[] enumValue) type(sites,Type.getType(enumValue[0]),context,method,guard);
    }

    private static void type(Map<Symbol,Set<Site>> sites,Type type,String kind,String method,String guard) {
        if(type.getSort()==Type.OBJECT) add(sites,type.getInternalName(),null,null,kind,method,guard);
        else if(type.getSort()==Type.ARRAY) type(sites,type.getElementType(),kind,method,guard);
        else if(type.getSort()==Type.METHOD) {
            for(Type arg:type.getArgumentTypes()) type(sites,arg,kind,method,guard);
            type(sites,type.getReturnType(),kind,method,guard);
        }
    }

    private static void add(Map<Symbol,Set<Site>> sites,String owner,String name,String desc,String type,String method,String guard) {
        if(owner==null) return;
        Site evidence=new Site(type,method,guard);
        sites.computeIfAbsent(new Symbol(owner,name,desc),s->new LinkedHashSet<>()).add(evidence);
        if(name!=null) sites.computeIfAbsent(new Symbol(owner,null,null),s->new LinkedHashSet<>()).add(evidence);
    }

    private record Gate(int literal,int call,int branch,int loaded,String mod) {}
    private static Map<Integer,String> guards(String owner,MethodNode method) {
        var gates=new ArrayList<Gate>();
        var insns=method.instructions;
        for(int i=0;i<insns.size();i++) {
            if(!(insns.get(i) instanceof JumpInsnNode jump) || (jump.getOpcode()!=Opcodes.IFEQ && jump.getOpcode()!=Opcodes.IFNE)) continue;
            var previous=previous(jump);
            if(!(previous instanceof MethodInsnNode call) || !call.owner.equals("net/fabricmc/loader/api/FabricLoader")
                || !call.name.equals("isModLoaded") || !call.desc.equals("(Ljava/lang/String;)Z")) continue;
            if(previous(call) instanceof LdcInsnNode ldc && ldc.cst instanceof String id)
                gates.add(new Gate(insns.indexOf(ldc),insns.indexOf(call),i,
                    jump.getOpcode()==Opcodes.IFEQ?i+1:insns.indexOf(jump.label),id));
        }
        if(gates.isEmpty()) return Map.of();
        var edges=new ArrayList<Set<Integer>>();
        for(int i=0;i<insns.size();i++) edges.add(new TreeSet<>());
        try {
            new Analyzer<>(new BasicInterpreter()) {
                @Override protected void newControlFlowEdge(int from,int to) { edges.get(from).add(to); }
                @Override protected boolean newControlFlowExceptionEdge(int from,int to) { edges.get(from).add(to); return true; }
            }.analyze(owner,method);
        } catch (AnalyzerException error) { return Map.of(); }
        var full=reachable(edges,-1,-1);
        var result=new TreeMap<Integer,String>();
        for(Gate gate:gates) {
            boolean extraEntry=false;
            for(int from=0;from<edges.size();from++) {
                for(int to:edges.get(from)) {
                    if(to>gate.literal() && to<=gate.branch() && from!=to-1) extraEntry=true;
                }
            }
            if(extraEntry || !full.get(gate.call())) continue;
            var without=reachable(edges,gate.branch(),gate.loaded());
            for(int i=0;i<insns.size();i++) if (full.get(i) && !without.get(i)) result.putIfAbsent(i,gate.mod());
        }
        return result;
    }

    private static AbstractInsnNode previous(AbstractInsnNode node) {
        var p=node.getPrevious();
        while(p!=null && p.getOpcode()<0) p=p.getPrevious();
        return p;
    }

    private static BitSet reachable(List<Set<Integer>> edges,int from,int to) {
        var visited=new BitSet();
        var queue=new ArrayDeque<Integer>();
        queue.add(0);
        while(!queue.isEmpty()) {
            int node=queue.remove();
            if(visited.get(node)) continue;
            visited.set(node);
            for(int target:edges.get(node)) if(node!=from || target!=to) queue.add(target);
        }
        return visited;
    }
}
