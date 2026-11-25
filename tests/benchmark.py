#!/usr/bin/env python3
"""Measure the installed CLI using an empty cache, then render its cached report."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time


def hashes(root):
    result = {}
    for path in root.rglob("*"):
        if path.is_file():
            with path.open("rb") as stream:
                result[str(path.relative_to(root))] = hashlib.file_digest(stream, "sha256").hexdigest()
    return result


def main():
    root, output = (Path(arg).resolve() for arg in sys.argv[1:])
    if not (root / "mods").is_dir():
        raise SystemExit("pass the Minecraft directory containing mods")
    if output.is_relative_to(root) or output == root.parent:
        raise SystemExit("write benchmark files outside the instance directories")
    output.mkdir(parents=True, exist_ok=True)
    before = hashes(root)
    metrics = {}
    binary = Path(__file__).resolve().parents[1] / "target/release/mcpreflight"
    scan = [binary, "scan", root]
    outputs = [
        ("standard_cold", [*scan, "--format", "json"], ".json"),
        ("full_warm", [*scan, "--format", "json", "--detail", "full"], "_FULL.json"),
        ("summary_warm", [*scan, "--format", "json", "--detail", "summary"], "_SUMMARY.json"),
        ("coverage_warm", [binary, "coverage", root], "_COVERAGE.json"),
        ("gzip_warm", [*scan, "--format", "jsonl", "--detail", "full", "--compress"], "_FULL.jsonl.gz"),
    ]
    with tempfile.TemporaryDirectory(prefix="mcpreflight-benchmark-") as cache:
        env = dict(os.environ, XDG_CACHE_HOME=cache)
        for label, command, suffix in outputs:
            file = output / ("MCPREFLIGHT_PHASE2" + suffix)
            start = time.monotonic()
            with file.open("wb") as stream:
                result = subprocess.run(command, env=env, stdout=stream, check=False)
            metrics[label] = dict(seconds=round(time.monotonic() - start, 3),
                                  exit=result.returncode, bytes=file.stat().st_size)
            print(label, metrics[label], flush=True)
            if label == "standard_cold":
                standard = json.loads(file.read_text())
                assert standard["coverage"]["analysis"]["absolute"]["checks"] > 0
                assert result.returncode == standard["exit_code"]
        repeated = subprocess.run(outputs[0][1], env=env, capture_output=True, check=False)
        identical = repeated.stdout == (output / "MCPREFLIGHT_PHASE2.json").read_bytes()
    after = hashes(root)
    changed = sorted(path for path in before.keys() | after.keys() if before.get(path) != after.get(path))
    metrics["integrity"] = dict(files_before=len(before), files_after=len(after),
                                repeat_identical=identical, changed=changed)
    (output / "MCPREFLIGHT_PHASE2_METRICS.json").write_text(json.dumps(metrics, indent=2) + "\n")
    print(metrics["integrity"])
    assert not changed and identical


if __name__ == "__main__":
    main()
