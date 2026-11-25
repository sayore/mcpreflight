#!/usr/bin/env python3
"""Exercise the installed binary. No fixture classes are run."""
import hashlib
import gzip
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import zipfile

PROJECT = Path(__file__).resolve().parents[1]
BIN = PROJECT / "target/release/mcpreflight"

def run(args, env=None):
    return subprocess.run(args, check=False, capture_output=True, text=True, env=env)

def put(path, value):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(value))

def archive(path, contents):
    with zipfile.ZipFile(path,"w",compression=zipfile.ZIP_DEFLATED) as jar:
        for name,data in sorted(contents.items()):
            jar.writestr(zipfile.ZipInfo(name,(2026,1,1,0,0,0)),data)

def mod(path, mod_id, version, classes=None, files=None, **metadata):
    descriptor = dict(schemaVersion=1,id=mod_id,version=version,**metadata)
    archive(path, {"fabric.mod.json": json.dumps(descriptor), **(classes or {}), **(files or {})})

def compile_java(scratch, label, sources, classpath=None):
    source = scratch/label/"src"
    binary = scratch/label/"bin"
    binary.mkdir(parents=True)
    paths = []
    for name, contents in sources.items():
        file = source/name
        file.parent.mkdir(parents=True,exist_ok=True)
        file.write_text(contents)
        paths.append(file)
    args = ["javac","--release","25","-d",binary]
    if classpath:
        args.extend(["-cp",classpath])
    result = run([*args,*paths])
    assert result.returncode == 0, result.stderr
    return {str(f.relative_to(binary)): f.read_bytes() for f in binary.rglob("*.class")}

def hashes(root):
    return {str(p.relative_to(root)):hashlib.sha256(p.read_bytes()).hexdigest()
            for p in root.rglob("*") if p.is_file()}

def invoke(instance, env, expected):
    before = hashes(instance)
    result = run([BIN,"scan",instance,"--format","json"],env)
    assert before == hashes(instance), "scan mutated fixture files"
    value = json.loads(result.stdout)
    assert result.returncode == expected, (result.returncode,result.stderr,value.get("coverage"),value.get("findings"))
    gaps=value["coverage"]["gaps"]
    assert all(not gap.startswith(("Fabric:","InterMed:","Uika:")) for gap in gaps), gaps
    return result.stdout, value

def codes(report):
    return {f["code"] for f in report["findings"]}

def main():
    with tempfile.TemporaryDirectory(prefix="mcpreflight-tests-") as tmp:
        root=Path(tmp)
        prism=root/"prism"
        instance=root/"instance"
        game=instance/"minecraft"
        mods=game/"mods"
        mods.mkdir(parents=True)
        game_jar=prism/"libraries/test/game/26.3/game-26.3.jar"
        game_jar.parent.mkdir(parents=True)
        vanilla=compile_java(root,"vanilla",{
            "net/minecraft/world/entity/Mob.java":
                "package net.minecraft.world.entity; public class Mob { private boolean isSunBurnTick(){return false;} }",
            "test/GameApi.java":"package test; public class GameApi { public static int required(){return 7;} }",
            "test/Needed.java":"package test; public class Needed {}",
            "optionalmod/Companion.java":"package optionalmod; public class Companion {}",
            "optionalmod/Guarded.java":"package optionalmod; public class Guarded {}",
        })
        assert all(int.from_bytes(v[6:8],"big")==69 for v in vanilla.values())
        archive(game_jar,vanilla)
        put(prism/"meta/net.minecraft/26.3.json",{"mainJar":{"name":"test:game:26.3"}})
        put(prism/"meta/net.fabricmc.fabric-loader/0.20.1.json",{})
        put(instance/"mmc-pack.json",{"components":[{"uid":"net.minecraft","version":"26.3"},{"uid":"net.fabricmc.fabric-loader","version":"0.20.1"}]})
        env = dict(os.environ,MCPREFLIGHT_PRISM_HOME=str(prism),XDG_CACHE_HOME=str(root/"cache"))
        child=compile_java(root,"graveyard",{"test/HostileGraveyardEntity.java":
            "package test; public class HostileGraveyardEntity extends net.minecraft.world.entity.Mob { protected boolean isSunBurnTick(){return true;} }"},game_jar)
        mod(mods/"graveyard.jar","graveyard","4.0.0",child,suggests={"optionalmod":"*"})
        _, control = invoke(instance,env,2)
        assert "FINAL_METHOD_OVERRIDE" not in codes(control)
        assert "FABRIC_RESOLUTION_FAILURE" not in codes(control)

        mod(mods/"aerialhell.jar","aerialhell","0.7.9",files={"aerialhell.classtweaker":
            "classTweaker v1 official\naccessible method net/minecraft/world/entity/Mob isSunBurnTick ()Z\n"},
            accessWidener="aerialhell.classtweaker")
        mod(mods/"rail-a.jar","railways","1.0.0")
        mod(mods/"rail-b.jar","railways","2.0.0")
        mod(mods/"reborncore-old.jar","reborncore","6.2.0")
        nested=root/"RebornCore-6.2.2.jar"
        mod(nested,"reborncore","6.2.2")
        mod(mods/"techreborn.jar","techreborn","6.2.2",files={"META-INF/jars/RebornCore-6.2.2.jar":nested.read_bytes()},
            jars=[{"file":"META-INF/jars/RebornCore-6.2.2.jar"}],depends={"reborncore":"~6.2.2"})
        text, positive = invoke(instance,env,2)
        assert {"FINAL_METHOD_OVERRIDE","DUPLICATE_MOD_ID"} <= codes(positive), positive["findings"]
        override=next(f for f in positive["findings"] if f["code"]=="FINAL_METHOD_OVERRIDE")
        assert override["evidence"]["reference"]["member"] == {"name":"isSunBurnTick","descriptor":"()Z"}
        causal=override["evidence"]["causality"]
        assert causal["causing_mods"] == ["aerialhell"] and causal["affected_mod"] == "graveyard"
        assert causal["access_flags"]["original_access"] == 2 and causal["access_flags"]["effective_access"] == 17
        reborn=next(m for m in positive["providers"] if m["id"]=="reborncore")
        assert reborn["version"]=="6.2.2" and "!/META-INF/jars/RebornCore-6.2.2.jar" in str(reborn)
        again,_=invoke(instance,env,2)
        cold,_=invoke(instance,dict(env,XDG_CACHE_HOME=str(root/"other-cache")),2)
        assert text == again == cold, "same inputs produced different JSON"
        full=run([BIN,"scan",instance,"--format","json","--detail","full"],env)
        assert full.returncode==2 and "raw" in json.loads(full.stdout)
        raw=json.loads(full.stdout)["raw"]
        assert all(r["symbol_id"]<len(raw["linkage_symbols"]) for r in raw["linkage_references"])
        summary=run([BIN,"scan",instance,"--format","json","--detail","summary"],env)
        assert summary.returncode==2 and len(summary.stdout)<len(text)<len(full.stdout)
        assert "raw" not in positive and "raw" not in json.loads(summary.stdout)
        zipped_args=[BIN,"scan",instance,"--format","jsonl","--detail","full","--compress"]
        zipped=subprocess.run(zipped_args,env=env,capture_output=True)
        zipped_again=subprocess.run(zipped_args,env=env,capture_output=True)
        assert zipped.returncode==2 and zipped.stdout==zipped_again.stdout
        rows=[json.loads(line) for line in gzip.decompress(zipped.stdout).splitlines()]
        assert rows[0]["type"]=="report" and any(row["type"]=="coverage" for row in rows)

        (game/"crash-reports").mkdir()
        (game/"crash-reports/crash-test.txt").write_text(
            "Minecraft Version: 26.3\n"
            "Caused by: java.lang.IncompatibleClassChangeError: class test.HostileGraveyardEntity "
            "overrides final method net.minecraft.world.entity.Mob.isSunBurnTick()Z\n")
        _, crashed=invoke(instance,env,1)
        assert any(f["code"]=="FINAL_METHOD_OVERRIDE" and f["start_blocker"] for f in crashed["findings"])

        (game/"crash-reports/crash-test.txt").unlink()
        mod(mods/"missing.jar","missing","1.0.0",child,
            entrypoints={"main":["test.MissingInitializer","test.HostileGraveyardEntity::missing"]})
        simple=compile_java(root,"entry",{"test/Simple.java":"package test; public class Simple {}"})
        mod(mods/"absent.jar","absent","1.0.0",simple,entrypoints={"main":["test.Simple::missing"]})
        _, required=invoke(instance,env,1)
        assert {"ENTRYPOINT_CLASS_ABSENT","ENTRYPOINT_MEMBER_ABSENT"} <= codes(required)

        loader=PROJECT/".components/jars/fabric-loader-0.20.1.jar"
        reference=compile_java(root,"reference",{"test/Required.java":
            """package test; public class Required {
              public Object call(){return new Needed();}
              public int use(){return GameApi.required();}
              public Object optional(){return new optionalmod.Companion();}
              public Object guarded(){
                if(!net.fabricmc.loader.api.FabricLoader.getInstance().isModLoaded("optionalmod")) return null;
                return new optionalmod.Guarded();
              }
              public java.util.function.Supplier<Needed> bootstrap(){return Needed::new;}
            }""",
            "test/PolySmoke.java":"""package test; import java.lang.invoke.*;
              public class PolySmoke {
                public static void main(String[] args) throws Throwable {
                  var identity=MethodHandles.identity(int.class);
                  if ((int)identity.invokeExact(3)!=3) throw new AssertionError();
                  var handle=MethodHandles.arrayElementVarHandle(int[].class);
                  if ((int)handle.get(new int[]{3},0)!=3) throw new AssertionError();
                }
              }"""},f"{game_jar}:{loader}")
        app=root/"required.jar"
        archive(app,reference)
        verified=run(["java","-Xverify:all","-cp",app,"test.PolySmoke"])
        assert verified.returncode==0, verified.stderr
        changed=compile_java(root,"changed",{"test/GameApi.java":"package test; public class GameApi {}"})
        new=root/"changed.jar"
        archive(new,changed)
        result=run(["java","-cp",PROJECT/".components/uika","net.exoego.uika.cli.Main","check",
                    "--old",game_jar,"--new",new,"--app",app,"--json","--fail-on","never"])
        assert result.returncode == 0, result.stderr
        findings=json.loads(result.stdout)["violations"]
        assert any(v["reason"]=="class removed" and v["reference"]["owner"]=="test/Needed" for v in findings)
        assert any(v["reason"]=="method removed" and v["reference"]["member"]=={"name":"required","descriptor":"()I"} for v in findings)

        # The absolute pass sees these independently of any before/after comparison.
        archive(game_jar,{**{k:v for k,v in vanilla.items() if k.endswith("/Mob.class")},**changed})
        (mods/"missing.jar").unlink()
        (mods/"absent.jar").unlink()
        mod(mods/"required.jar","required","1.0.0",reference,suggests={"optionalmod":"*"})
        _, current=invoke(instance,env,2)
        groups=json.loads(run([BIN,"coverage",instance],env).stdout)["coverage"]["reference_groups"]
        assert any(g["mode"]=="absolute" and g["cause"]=="MISSING_CLASS" and g["owner"]=="test/Needed" for g in groups)
        assert any(g["mode"]=="absolute" and g["cause"]=="MISSING_METHOD" and g["owner"]=="test/GameApi" for g in groups)
        assert any(g["owner"]=="optionalmod/Companion" and g["classification"]=="OPTIONAL_CANDIDATE" for g in groups)
        assert any(g["owner"]=="optionalmod/Guarded" and g["classification"]=="GUARDED_AT_ATTRIBUTED_SITES" for g in groups)
        assert current["coverage"]["analysis"]["absolute"]["signature_polymorphic"]>=2
        full=json.loads(run([BIN,"scan",instance,"--format","json","--detail","full"],env).stdout)["raw"]
        assert any("BOOTSTRAP" in r.get("semantics",{}).get("types",[]) for r in full["linkage_references"])
        assert run([BIN,"repair","build","FINAL_METHOD_OVERRIDE","--output",root/"patches","--instance",instance],env).returncode==2

    print("Synthetic acceptance passed: override, duplicate, nested provider, Java 25, optional, required, determinism and read-only")
    if len(sys.argv) > 1:
        real_acceptance(Path(sys.argv[1]).resolve())

def real_acceptance(source):
    if not (source/"mods").is_dir():
        source = source/"minecraft"
    with tempfile.TemporaryDirectory(prefix="mcpreflight-graveyard-") as tmp:
        root=Path(tmp)
        game=root/"minecraft"
        (game/"mods").mkdir(parents=True)
        for name in ("mmc-pack.json","instance.cfg"):
            if (source.parent/name).exists():
                shutil.copy2(source.parent/name,root/name)
        for prefix in ("graveyard","fabric-api-","villagertradingplus","geckolib"):
            jars=list((source/"mods").glob(prefix+"*.jar"))
            assert jars, prefix
            for jar in jars:
                (game/"mods"/jar.name).symlink_to(jar)
        env=dict(os.environ,XDG_CACHE_HOME=str(root.parent/(root.name+"-cache")))
        try:
            _, report=invoke(root,env,2)
            assert "FINAL_METHOD_OVERRIDE" not in codes(report)
            for jar in (source/"mods").glob("aerialhell*.jar"):
                (game/"mods"/jar.name).symlink_to(jar)
            _, report=invoke(root,env,2)
            assert any(f["code"]=="FINAL_METHOD_OVERRIDE" and
                       f["evidence"]["source_class"]=="com/lion/graveyard/entities/HostileGraveyardEntity"
                       and f["evidence"]["reference"]["member"]=={"name":"isSunBurnTick","descriptor":"()Z"}
                       for f in report["findings"]), report["findings"]
        finally:
            shutil.rmtree(env["XDG_CACHE_HOME"],ignore_errors=True)
    print("Real Graveyard/Aerial Hell acceptance passed")

if __name__ == "__main__":
    main()
