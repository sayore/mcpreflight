#!/usr/bin/env python3
"""Validate sandbox and approval gates without executing Minecraft or mods."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
from benchmark import hashes

BIN = Path(__file__).resolve().parents[1] / "target/release/mcpreflight"


def call(*arguments, expected=0, env=None):
    result = subprocess.run([BIN, *arguments], capture_output=True, env=env, check=False)
    assert result.returncode == expected, (arguments, result.returncode, result.stderr[:512])
    return result


def main():
    root, artifact, output = (Path(value).resolve() for value in sys.argv[1:])
    assert not output.is_relative_to(root.parent)
    output.mkdir(parents=True, exist_ok=True)
    before = hashes(root)
    with tempfile.TemporaryDirectory(prefix="mcpreflight-validation-fixture-") as tmp:
        state = Path(tmp)
        env = dict(
            os.environ,
            XDG_STATE_HOME=str(state),
            AWS_SECRET_ACCESS_KEY="mcpreflight-dummy-secret",
            GITHUB_TOKEN="mcpreflight-dummy-token",
            WAYLAND_DISPLAY="wayland-99",
            DISPLAY=":99",
            DBUS_SESSION_BUS_ADDRESS="unix:path=/tmp/mcpreflight-dummy-dbus",
            XAUTHORITY="/tmp/mcpreflight-dummy-xauth",
            MCPREFLIGHT_ENV_SENTINEL="must-not-leak",
        )
        probe = json.loads(call("validate", "probe", env=env).stdout)
        assert probe["network_namespace_distinct"] and probe["pid_namespace_distinct"]
        assert probe["source_read_only"] and probe["stage_writable"] and probe["descendant_sentinel_absent"]
        assert probe["host_display_and_dbus_hidden"] and probe["host_gpu_hidden"] and probe["env_scrubbed"]
        assert probe["graphics_probe"]["xvfb_started"] and probe["graphics_probe"]["mesa_software_renderer"]
        assert probe["external_routes"] == 0
        refused = call("validate", "run", root, "--sandbox", expected=2, env=env)
        assert b"explicit --approve-runtime" in refused.stderr
        refused = call("validate", "run", root, "--approve-runtime", expected=2, env=env)
        assert b"requires --sandbox" in refused.stderr
        assert not (state / "mcpreflight").exists()
        assert call("validate", "report", "../outside", expected=2, env=env).stderr
        report = state / "mcpreflight/validation/run-fixture/report.json"
        report.parent.mkdir(parents=True)
        expected_report = dict(schema="mcpreflight-runtime-validation/v1",run_id="run-fixture",exit_code=2)
        report.write_text(json.dumps(expected_report))
        assert json.loads(call("validate","report","run-fixture",expected=2,env=env).stdout) == expected_report
        verified = json.loads(call("repair","validate","reliable-gliders-emi-mitigation","--artifact",artifact,
                                  "--instance",root,expected=2,env=env).stdout)
        assert verified["state"]=="STATIC_ARTIFACT_VERIFIED" and verified["dynamic"]["state"]=="NOT_AUTHORIZED"
        aerial_dir = artifact / "aerialhell-graveyard-invoker"
        if aerial_dir.is_dir():
            aerial_verified = json.loads(call("repair","validate","aerialhell-graveyard-invoker","--artifact",aerial_dir,
                                             "--instance",root,expected=2,env=env).stdout)
            assert aerial_verified["state"]=="STATIC_ARTIFACT_VERIFIED" and aerial_verified["dynamic"]["state"]=="NOT_AUTHORIZED"
        datasync = json.loads(call("repair","validate","datasync","--instance",root,expected=2,env=env).stdout)
        assert datasync["state"]=="PLAN_ONLY"
        plan = json.loads(call("validate", "plan", root, env=env).stdout)
        assert plan["runtime"]["state"] == "NOT_AUTHORIZED"
        assert plan["synthetic_isolation_probe"]["state"]=="PASSED_SYNTHETIC_PROBE"
        assert any(f["code"]=="FINAL_METHOD_OVERRIDE" for f in plan["static_baseline"]["findings"])
    assert hashes(root)==before
    (output/"PHASE4_PLAN.json").write_text(json.dumps(plan,indent=2)+"\n")
    (output/"PHASE4_VALIDATION.json").write_text(json.dumps(dict(isolation=probe,
        production_files=len(before), changed=[],repair_artifact=verified,
        runtime_authorized=False,minecraft_launched=False),indent=2)+"\n")
    print(f"Phase 4 synthetic gates passed; {len(before)} production hashes unchanged")


if __name__ == "__main__":
    main()
