#!/usr/bin/env python3
"""Compare a metadata mitigation in a disposable static instance. Never launch mods."""
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import zipfile

from benchmark import hashes

PROJECT = Path(__file__).resolve().parents[1]
BIN = PROJECT / "target/release/mcpreflight"


def command(*args, expected=0):
    run = subprocess.run([BIN, *args], capture_output=True, check=False)
    assert run.returncode==expected,(args,run.returncode,run.stderr[:512],run.stdout[:512])
    return json.loads(run.stdout)


def evidence(report):
    raw=report["raw"]
    artifacts=raw["linkage_artifacts"]
    symbols=raw["linkage_symbols"]
    return {
        (record["type"],record["cause"],record["source_class"],
         artifacts[record["source_id"]]["id"] if "source_id" in record else None,
         json.dumps(symbols[record["symbol_id"]],sort_keys=True),record["occurrences"])
        for record in raw["linkage_references"]
    }


def main():
    root,output=(Path(arg).resolve() for arg in sys.argv[1:])
    if output.is_relative_to(root.parent):
        raise SystemExit("artifact output must be outside the Prism instance")
    output.mkdir(parents=True,exist_ok=True)
    before_hashes=hashes(root)
    report=command("scan",root,"--format","json","--detail","full",expected=1)
    (output/"PHASE3_SCAN.json").write_text(json.dumps(report,ensure_ascii=False,separators=(",",":"))+"\n")
    plan=command("repair","plan",root)
    (output/"REPAIR_PLAN.json").write_text(json.dumps(plan,indent=2)+"\n")
    with tempfile.TemporaryDirectory(prefix="mcpreflight-repair-") as scratch:
        scratch=Path(scratch)
        for code in ("FINAL_METHOD_OVERRIDE","METHOD_DESCRIPTOR_MISMATCH"):
            r=subprocess.run([BIN,"repair","build",code,"--instance",root,"--output",scratch/"blocked"],
                             capture_output=True,check=False)
            assert r.returncode==2 and not (scratch/"blocked").exists()
        r=subprocess.run([BIN,"repair","build","ENTRYPOINT_CLASS_ABSENT","--instance",root,"--output",root/"patches"],
                         capture_output=True,check=False)
        assert r.returncode==2 and b"outside the production instance" in r.stderr
        arguments=("repair","build","ENTRYPOINT_CLASS_ABSENT","--instance",root,"--output")
        first=command(*arguments,output/"patches")
        second=command(*arguments,scratch/"rebuild")
        repair=Path(first["artifact"])
        patch=repair/"patched.jar"
        assert patch.read_bytes()==(Path(second["artifact"])/"patched.jar").read_bytes()
        verify=command("repair","verify",repair)
        assert verify==first["verification"]
        manifest=json.loads((repair/"manifest.json").read_text())
        with zipfile.ZipFile(manifest["source"]) as before, zipfile.ZipFile(patch) as after:
            assert sorted(before.namelist())==sorted(after.namelist())
            changed=[name for name in before.namelist() if before.read(name)!=after.read(name)]
            assert changed==["fabric.mod.json"]
        fixture=scratch/"prism-instance"
        mods=fixture/"minecraft/mods"
        mods.mkdir(parents=True)
        for file in ("mmc-pack.json","instance.cfg"):
            shutil.copy2(root.parent/file,fixture/file)
        source=Path(manifest["source"])
        for jar in (root/"mods").glob("*.jar"):
            (mods/jar.name).symlink_to(patch if jar.resolve()==source else jar.resolve())
        alternate=command("scan",fixture,"--format","json","--detail","full",expected=2)
        assert not any(f["code"]=="ENTRYPOINT_CLASS_ABSENT" and f["evidence"].get("mod")=="reliable_gliders"
                       for f in alternate["findings"])
        before_evidence=evidence(report)
        after_evidence=evidence(alternate)
        assert not after_evidence-before_evidence, "new symbolic evidence differs in staged instance"
        tampered=Path(second["artifact"])/"patched.jar"
        with tampered.open("ab") as fd: fd.write(b"tamper")
        bad=subprocess.run([BIN,"repair","verify",Path(second["artifact"])],capture_output=True,check=False)
        assert bad.returncode==2
    after_hashes=hashes(root)
    assert before_hashes==after_hashes
    result=dict(production_files_checked=len(before_hashes),changed_files=[],reproducible=True,
        changed_archive_entries=changed,bytecode_entries_identical=verify["delta"]["class_entries_unchanged"],
        symbolic_evidence_before=len(before_evidence),symbolic_evidence_after=len(after_evidence),
        new_symbolic_evidence=len(after_evidence-before_evidence),emi_entrypoint_absent_after=True,
        original_sha256=hashlib.sha256(source.read_bytes()).hexdigest(),runtime_verification="not run")
    (output/"REPAIR_VALIDATION.json").write_text(json.dumps(result,indent=2)+"\n")
    print(json.dumps(result))


if __name__=="__main__":
    main()
