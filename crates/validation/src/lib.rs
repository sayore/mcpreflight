//! Authorized, fail-closed Linux runtime validation beside the static scanner.
mod fixture;
mod sandbox;
pub use fixture::FixtureInput;

use anyhow::{Context, Result, bail, ensure};
use mcpreflight_instance::Instance;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    env,
    fs::{self, File},
    io::{Read, Write},
    path::{Component, Path, PathBuf},
};

const SCHEMA: &str = "mcpreflight-runtime-validation/v1";
const PATCH_ID_EMI: &str = "reliable-gliders-emi-mitigation";
const PATCH_ID_AERIAL: &str = "aerialhell-graveyard-invoker";
const PATCH_ID_GRAVEYARD_LIGHT: &str = "graveyard-smoldering-light-guard";
const PATCH_ID_SOPH_FLUID: &str = "sophisticatedbackpacks-fluid-config-guard";

pub fn probe() -> Result<Value> {
    sandbox::probe()
}

fn summary(scan: &Value) -> Value {
    json!({"input_sha256":scan["input_sha256"],"exit_code":scan["exit_code"],
        "findings":scan["findings"],"coverage_gaps":scan["coverage_gaps"],"analysis":scan["analysis"]["absolute"]})
}

fn cases() -> Value {
    json!([
        {"id":PATCH_ID_AERIAL,"state":"LOCAL_ADAPTATION_RECIPE_AVAILABLE",
         "requires":["pass --patch with explicitly selected verified Aerial Hell Invoker artifact",
                     "export Mob and inspect private original plus distinct bridge",
                     "exercise both entity registrations and day/night/shade behavior in a synthetic world"],
         "license":"Aerial Hell declares CC BY-NC-SA 4.0 (local personal adaptation only; non-redistributable)"},
        {"id":PATCH_ID_EMI,"state":"STATIC_ARTIFACT_AVAILABLE",
         "requires":["pass --patch with explicitly selected verified metadata artifact",
                     "inspect EMI/JEI reload and verify crafting, gliding and repair separately"],
         "excluded_claim":"metadata mitigation does not restore the EMI anvil display"},
        {"id":"datasync","state":"PLAN_ONLY",
         "reason":"function and license approvals absent; no auth fixture or real authentication requested"}
    ])
}

pub fn plan(path: &Path) -> Result<Value> {
    let instance = Instance::load(path)?;
    let static_report = mcpreflight_orchestration::scan(path)?;
    let sandbox = match probe() {
        Ok(result) => result,
        Err(error) => json!({"state":"BLOCKED","reason":format!("{error:#}")}),
    };
    Ok(
        json!({"schema":SCHEMA,"state":"PLAN_ONLY","minecraft":instance.version,
        "sandbox_policy":sandbox::policy(),"synthetic_isolation_probe":sandbox,"static_baseline":summary(&static_report),
        "runtime":{"state":"NOT_AUTHORIZED","steps":["explicitly identify patch when desired",
            "hash production files","prepare isolated static snapshot","compare symbolic evidence",
            "run offline with Mixin export and JVM verification","inspect initialization evidence",
            "run qualified synthetic behavior cases when a harness is available","compare production hashes"]},
        "cases":cases()}),
    )
}

fn state_root() -> Result<PathBuf> {
    let base = env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/state")))
        .context("XDG_STATE_HOME or HOME must be available")?;
    ensure!(
        base.is_absolute() && !base.components().any(|part| part == Component::ParentDir),
        "state path must be an absolute path without parent traversal"
    );
    Ok(base.join("mcpreflight/validation"))
}

fn writable_destination(path: &Path, instance: &Instance) -> Result<PathBuf> {
    let existing = path
        .ancestors()
        .find(|p| p.exists())
        .context("state destination has no existing parent")?;
    let resolved = existing.canonicalize()?.join(path.strip_prefix(existing)?);
    ensure!(
        !resolved.starts_with(instance.root.canonicalize()?)
            && !resolved.starts_with(instance.prism_root.canonicalize()?),
        "validation state must be outside the production Prism instance"
    );
    Ok(resolved)
}

fn hash(path: &Path) -> Result<String> {
    let mut digest = Sha256::new();
    let mut input = File::open(path)?;
    std::io::copy(&mut input, &mut digest)?;
    Ok(format!("{:x}", digest.finalize()))
}

fn hash_tree(root: &Path, path: &Path, manifest: &mut BTreeMap<String, String>) -> Result<()> {
    let stat = fs::symlink_metadata(path)?;
    let name = path.strip_prefix(root)?.to_string_lossy().into_owned();
    if stat.is_dir() {
        let mut children = fs::read_dir(path)?
            .map(|r| r.map(|entry| entry.path()))
            .collect::<std::io::Result<Vec<_>>>()?;
        children.sort();
        for child in children {
            hash_tree(root, &child, manifest)?;
        }
    } else if stat.is_file() {
        manifest.insert(name, hash(path)?);
    } else if stat.is_symlink() {
        manifest.insert(name, format!("symlink:{}", fs::read_link(path)?.display()));
    } else {
        manifest.insert(name, "special-file-not-read".into());
    }
    Ok(())
}

fn production_hashes(instance: &Instance) -> Result<BTreeMap<String, String>> {
    let mut manifest = BTreeMap::new();
    hash_tree(&instance.prism_root, &instance.root, &mut manifest)?;
    for name in ["mmc-pack.json", "instance.cfg"] {
        let path = instance.prism_root.join(name);
        if path.exists() {
            hash_tree(&instance.prism_root, &path, &mut manifest)?;
        }
    }
    Ok(manifest)
}

fn read_data(path: &Path) -> Result<Value> {
    Ok(serde_json::from_slice(&fs::read(path)?)?)
}

fn patch_directory(path: &Path) -> Result<PathBuf> {
    let path = path.canonicalize()?;
    if path.join("manifest.json").is_file() {
        Ok(path)
    } else if path.join(PATCH_ID_EMI).join("manifest.json").is_file() {
        Ok(path.join(PATCH_ID_EMI))
    } else if path.join(PATCH_ID_AERIAL).join("manifest.json").is_file() {
        Ok(path.join(PATCH_ID_AERIAL))
    } else if path
        .join(PATCH_ID_GRAVEYARD_LIGHT)
        .join("manifest.json")
        .is_file()
    {
        Ok(path.join(PATCH_ID_GRAVEYARD_LIGHT))
    } else if path
        .join(PATCH_ID_SOPH_FLUID)
        .join("manifest.json")
        .is_file()
    {
        Ok(path.join(PATCH_ID_SOPH_FLUID))
    } else {
        Ok(path.join(PATCH_ID_EMI))
    }
}

struct Patch {
    finding_id: String,
    source: PathBuf,
    copy: PathBuf,
}

fn patch_copy(path: &Path, instance: &Instance, root: &Path, index: usize) -> Result<Patch> {
    let directory = patch_directory(path)?;
    // Copy into private run-owned storage BEFORE verification to eliminate TOCTOU on external patch dirs.
    let private_dir = root.join(format!("patch-{index}"));
    fs::create_dir(&private_dir)?;
    let private_manifest = private_dir.join("manifest.json");
    let copy = private_dir.join("patched.jar");
    fs::copy(directory.join("manifest.json"), &private_manifest)?;
    fs::copy(directory.join("patched.jar"), &copy)?;
    let verified = mcpreflight_repair::verify(&private_dir)?;
    let manifest = read_data(&private_manifest)?;
    let finding_id = verified["finding_id"]
        .as_str()
        .context("verified patch finding_id unavailable")?
        .to_owned();
    let source = Path::new(
        manifest["source"]
            .as_str()
            .context("patch source unavailable")?,
    )
    .canonicalize()?;
    ensure!(
        source.parent() == Some(instance.mods.canonicalize()?.as_path()),
        "patch archive is not bound to this instance's top-level mods"
    );
    ensure!(
        Some(hash(&copy)?.as_str()) == verified["patched_sha256"].as_str()
            && Some(hash(&source)?.as_str()) == verified["source_sha256"].as_str(),
        "patch source or artifact changed"
    );
    Ok(Patch {
        finding_id,
        source,
        copy,
    })
}

fn active_mods(instance: &Instance) -> Result<Vec<(String, PathBuf)>> {
    let mods = instance.mods.canonicalize()?;
    let mut result = Vec::new();
    for entry in fs::read_dir(&mods)? {
        let entry = entry?;
        if entry.path().extension().is_none_or(|ext| ext != "jar") {
            continue;
        }
        let name = entry
            .file_name()
            .into_string()
            .map_err(|_| anyhow::anyhow!("invalid mod filename encoding"))?;
        let real = entry.path().canonicalize()?;
        ensure!(
            real.starts_with(&mods) && real.is_file(),
            "mod escapes the production mods directory: {name}"
        );
        result.push((name, real));
    }
    result.sort();
    Ok(result)
}

fn static_fixture(
    instance: &Instance,
    root: &Path,
    mods: &[(String, PathBuf)],
    patches: &[Patch],
    runtime_fixture: Option<&Path>,
) -> Result<Value> {
    let snapshot = root.join("static");
    let destination = snapshot.join("minecraft/mods");
    fs::create_dir_all(&destination)?;
    fs::copy(
        instance.prism_root.join("mmc-pack.json"),
        snapshot.join("mmc-pack.json"),
    )?;
    fs::write(
        snapshot.join("instance.cfg"),
        format!(
            "OverrideJavaLocation=true\nJavaPath={}\n",
            instance.java.display()
        ),
    )?;
    for (name, origin) in mods {
        let source = patches
            .iter()
            .find(|p| &p.source == origin)
            .map_or(origin, |p| &p.copy);
        std::os::unix::fs::symlink(source, destination.join(name))?;
    }
    if let Some(fixture) = runtime_fixture {
        std::os::unix::fs::symlink(fixture, destination.join(fixture::FILE_NAME))?;
    }
    mcpreflight_orchestration::scan(&snapshot)
}

fn symbolic_evidence(scan: &Value) -> BTreeSet<String> {
    scan["reference_evidence"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|row| row["source"]["id"].as_str() != Some("mcpreflight_runtime_fixture"))
        .map(|row| {
            json!({
        "type":row["type"],"cause":row["cause"],"owner":row["owner"],"kind":row["kind"],
        "member":row["member"],"descriptor":row["descriptor"],"source_class":row["source_class"],
        "source_mod":row["source"]["id"],"occurrences":row["occurrences"]
    }).to_string()
        })
        .collect()
}

fn validated_guest_path(root: &Path, rel: &str) -> Option<PathBuf> {
    let candidate = root.join(rel).canonicalize().ok()?;
    if !candidate.starts_with(root.canonicalize().ok()?) || !candidate.is_file() {
        return None;
    }
    Some(candidate)
}

fn runtime(
    instance: &Instance,
    root: &Path,
    mods: &[(String, PathBuf)],
    patches: &[Patch],
    runtime_fixture: Option<&Path>,
    wall_seconds: u64,
) -> Result<Value> {
    ensure!(
        instance.version == "26.3" && instance.loader_version == "0.20.1",
        "runtime adapter is limited to inspected Minecraft 26.3 / Fabric 0.20.1"
    );
    let asset = instance
        .asset_index
        .as_deref()
        .context("local Minecraft asset index is not declared")?;
    ensure!(
        asset
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'.' || byte == b'-')
            && !asset.is_empty()
            && asset != "."
            && asset != "..",
        "invalid asset index"
    );
    ensure!(
        instance
            .assets
            .join("indexes")
            .join(format!("{asset}.json"))
            .is_file()
            && instance.assets.join("objects").is_dir(),
        "local assets unavailable; runtime never downloads"
    );
    let jdk = instance
        .java
        .parent()
        .and_then(Path::parent)
        .context("trusted Java home unavailable")?;
    ensure!(
        jdk.join("lib/modules").is_file() && !jdk.starts_with(&instance.prism_root),
        "isolated Java requires a host JDK"
    );
    ensure!(
        Path::new("/usr/bin/Xvfb").is_file(),
        "private Xvfb is unavailable"
    );

    let work = root.join("work");
    for path in ["game/mods", "home", "home/config", "home/cache"] {
        fs::create_dir_all(work.join(path))?;
    }
    fs::write(
        work.join("game/options.txt"),
        b"preferredGraphicsBackend:\"opengl\"\nonboardAccessibility:false\n",
    )?;
    let launcher = root.join("launch.sh");
    fs::write(&launcher, include_bytes!("launch.sh"))?;
    let mut command = sandbox::command(&work, wall_seconds);
    command
        .args(["--ro-bind"])
        .arg(jdk)
        .arg("/input/jdk")
        .arg("--ro-bind")
        .arg(&launcher)
        .arg("/input/launch.sh")
        .arg("--ro-bind")
        .arg(
            instance
                .assets
                .join("indexes")
                .join(format!("{asset}.json")),
        )
        .arg(format!("/input/assets/indexes/{asset}.json"))
        .arg("--ro-bind")
        .arg(instance.assets.join("objects"))
        .arg("/input/assets/objects")
        .arg("--ro-bind")
        .arg(&instance.minecraft)
        .arg("/input/minecraft.jar");
    let mut classpath = vec!["/input/minecraft.jar".to_owned()];
    for (i, lib) in instance.libraries.iter().enumerate() {
        let guest = format!("/input/lib/{i}.jar");
        command.arg("--ro-bind").arg(lib).arg(&guest);
        classpath.push(guest);
    }
    for (i, (name, origin)) in mods.iter().enumerate() {
        let read_only = format!("/production/mods/{i}.jar");
        command.arg("--ro-bind").arg(origin).arg(&read_only);
        let guest = format!("/stage/game/mods/{name}");
        if let Some(patch) = patches.iter().find(|p| &p.source == origin) {
            command.arg("--ro-bind").arg(&patch.copy).arg(guest);
        } else {
            command.arg("--symlink").arg(read_only).arg(guest);
        }
    }
    if let Some(fixture) = runtime_fixture {
        command
            .arg("--ro-bind")
            .arg(fixture)
            .arg(format!("/stage/game/mods/{}", fixture::FILE_NAME));
    }
    command.args(["--chdir", "/stage/game"]);
    sandbox::limit_with_cpu(&mut command, wall_seconds.saturating_mul(4).max(115));
    command
        .args([
            "/usr/bin/sh",
            "/input/launch.sh",
            "/input/jdk/bin/java",
            "-Xms256m",
            "-Xmx6144m",
            "-XX:ActiveProcessorCount=4",
            "-XX:CompressedClassSpaceSize=128m",
            "-Xverify:all",
            "-Dmixin.debug.export=true",
            "-Djava.io.tmpdir=/tmp",
            "-Duser.home=/stage/home",
            "-Dfabric.gameJarPath=/input/minecraft.jar",
            "-cp",
        ])
        .arg(classpath.join(":"))
        .args([
            "net.fabricmc.loader.impl.launch.knot.KnotClient",
            "--username",
            "PreflightFixture",
            "--version",
            "26.3",
            "--gameDir",
            "/stage/game",
            "--assetsDir",
            "/input/assets",
            "--assetIndex",
            asset,
            "--uuid",
            "00000000000000000000000000000000",
            "--accessToken",
            "0",
            "--versionType",
            "isolated-preflight",
        ]);
    let log = root.join("console.log");
    let status = sandbox::execute(command, &log)?;
    let mut console_bytes = Vec::new();
    File::open(&log)?
        .take(33554432)
        .read_to_end(&mut console_bytes)?;
    let console = String::from_utf8_lossy(&console_bytes);
    let exports = work.join("game/.mixin.out/class");
    let mut files = BTreeMap::new();
    if exports
        .canonicalize()
        .is_ok_and(|path| path.starts_with(&work))
    {
        hash_tree(&work, &exports, &mut files)?;
    }
    let mob = validated_guest_path(
        &work,
        "game/.mixin.out/class/net/minecraft/world/entity/Mob.class",
    );
    let mob_symbols = if let Some(path) = mob {
        let mut javap = sandbox::command(&work, 10);
        javap.arg("--ro-bind").arg(jdk).arg("/input/jdk");
        sandbox::limit(&mut javap);
        let output = javap
            .args(["/input/jdk/bin/javap", "-p", "-s"])
            .arg(Path::new("/stage").join(path.strip_prefix(&work)?))
            .output()?;
        let text = String::from_utf8_lossy(&output.stdout);
        let vanilla = text.lines().find(|line| line.contains("isSunBurnTick()"));
        let invoker = text
            .lines()
            .find(|line| line.contains("mcpreflight$invokeVanillaSunBurnTick()"));
        json!({
            "javap_exit_code": output.status.code(),
            "vanilla_method": vanilla,
            "vanilla_is_private": vanilla.is_some_and(|line| line.trim_start().starts_with("private ")),
            "review_invoker": invoker,
            "invoker_present": invoker.is_some()
        })
    } else {
        Value::Null
    };
    let errors = console
        .lines()
        .filter(|line| {
            !line.contains("Fernflower could not be loaded")
                && [
                    "IncompatibleClassChangeError",
                    "VerifyError",
                    "MixinApplyError",
                    "NoSuchMethodError",
                    "LinkageError",
                    "NoClassDefFoundError",
                    "AbstractMethodError",
                    "IllegalAccessError",
                ]
                .iter()
                .any(|marker| line.contains(marker))
        })
        .take(30)
        .collect::<Vec<_>>();
    let graphics_issues = console
        .lines()
        .filter(|line| {
            [
                "GLFW error",
                "libEGL",
                "libGLX",
                "GLXBad",
                "Failed to create window",
                "nvidia",
                "MESA-EGL",
                "Vulkan",
            ]
            .iter()
            .any(|marker| line.contains(marker))
        })
        .take(20)
        .collect::<Vec<_>>();
    let crash_markers = classify_runtime_crashes(&console);
    let behavior = fixture::observe(&work, runtime_fixture).unwrap_or_else(
        |error| json!({"state":"FIXTURE_RESULT_REJECTED","reason":format!("{error:#}")}),
    );
    let dynamic_state = if !errors.is_empty() {
        "LINKAGE_OR_VERIFICATION_ERROR_OBSERVED"
    } else if !crash_markers.is_empty() {
        "RUNTIME_CRASH_OBSERVED"
    } else {
        "OBSERVED_PROCESS_ONLY"
    };
    Ok(
        json!({"process_exit_code":status.code(),"wall_timeout":matches!(status.code(),Some(124|137)),
        "wall_seconds":wall_seconds,
        "state":dynamic_state,
        "jvm_verification":{"flag":"-Xverify:all","scope":"classes defined in this run","observed_errors":errors,
            "complete":false},
        "runtime_crashes":{"observed":!crash_markers.is_empty(),"markers":crash_markers},
        "graphics_observations":{"profile":"xvfb-mesa-llvmpipe","sandbox_graphics_markers":graphics_issues,
            "distinguished_from_mod_conflicts":true},
        "minecraft_initialization":{"loader_message":console.contains("Loading Minecraft 26.3"),
            "resource_reload_observed":console.contains("Reloading ResourceManager"),
            "classification":"observational markers only"},
        "mixin_exports":{"requested":true,"files":files,"mob":mob_symbols},
        "behavior":behavior,
        "qualification":"NOT_QUALIFIED","console":"console.log"}),
    )
}

fn classify_runtime_crashes(console: &str) -> Vec<String> {
    console
        .lines()
        .filter(|line| {
            [
                "Could not execute entrypoint stage",
                "Game crashed! Crash report saved to:",
                "Caused by: java.lang.IllegalArgumentException:",
                "Caused by: java.lang.IllegalStateException:",
                "Caused by: java.lang.NullPointerException:",
            ]
            .iter()
            .any(|marker| line.contains(marker))
        })
        .take(20)
        .map(str::to_owned)
        .collect()
}

pub fn run(
    path: &Path,
    sandbox_requested: bool,
    approved: bool,
    patches: &[PathBuf],
    runtime_fixture: Option<FixtureInput<'_>>,
    timeout_seconds: Option<u64>,
) -> Result<Value> {
    ensure!(sandbox_requested, "runtime validation requires --sandbox");
    ensure!(
        approved,
        "runtime execution requires explicit --approve-runtime"
    );
    let wall_seconds = timeout_seconds
        .unwrap_or(sandbox::WALL_SECONDS)
        .clamp(30, 300);
    let instance = Instance::load(path)?;
    let probe_result = probe()?;
    let parent = writable_destination(&state_root()?, &instance)?;
    fs::create_dir_all(&parent)?;
    let root = tempfile::Builder::new()
        .prefix("run-")
        .tempdir_in(&parent)?
        .keep();
    let id = root
        .file_name()
        .context("no run ID")?
        .to_string_lossy()
        .into_owned();
    let before = production_hashes(&instance)?;
    let mut report = json!({"schema":SCHEMA,"run_id":id,"sandbox_policy":sandbox::policy(),
        "isolation":probe_result,"cases":cases(),"static":{},"dynamic":{"state":"NOT_STARTED"}});
    let result = (|| -> Result<()> {
        let baseline = mcpreflight_orchestration::scan(path)?;
        report["static"]["baseline"] = summary(&baseline);
        let mut staged_patches: Vec<Patch> = Vec::new();
        let mut seen_sources = BTreeSet::new();
        for (idx, p) in patches.iter().enumerate() {
            let staged = patch_copy(p, &instance, &root, idx)?;
            ensure!(
                seen_sources.insert(staged.source.clone()),
                "conflicting patch composition: multiple patches target {}",
                staged.source.display()
            );
            staged_patches.push(staged);
        }
        let staged_fixture = runtime_fixture
            .map(|input| fixture::copy(input, &instance.prism_root, &root))
            .transpose()?;
        let mods = active_mods(&instance)?;
        let prepared = static_fixture(
            &instance,
            &root,
            &mods,
            &staged_patches,
            staged_fixture.as_deref(),
        )?;
        report["static"]["staging"] = summary(&prepared);
        let baseline_evidence = symbolic_evidence(&baseline);
        let prepared_evidence = symbolic_evidence(&prepared);
        let new = prepared_evidence.difference(&baseline_evidence).count();
        report["static"]["comparison"] = json!({"baseline":baseline_evidence.len(),"staging":prepared_evidence.len(),"new":new,
            "profile":"fresh configs, no production saves or account state"});
        ensure!(
            baseline["analysis"]["absolute"]["checks"]
                .as_u64()
                .is_some_and(|count| count > 0)
                && prepared["analysis"]["absolute"]["checks"]
                    .as_u64()
                    .is_some_and(|count| count > 0),
            "static baseline and staging both require symbolic coverage"
        );
        ensure!(
            new == 0,
            "staging introduced {new} new symbolic evidence groups; runtime withheld"
        );
        for staged in &staged_patches {
            if staged.finding_id == "ENTRYPOINT_CLASS_ABSENT" {
                let still_broken = prepared["findings"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .any(|f| {
                        f["code"] == "ENTRYPOINT_CLASS_ABSENT"
                            && f["evidence"]["mod"] == "reliable_gliders"
                    });
                ensure!(
                    !still_broken,
                    "configured patch did not remove the expected optional EMI declaration"
                );
            } else if staged.finding_id == "FINAL_METHOD_OVERRIDE" {
                let still_broken = prepared["findings"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .any(|f| f["code"] == "FINAL_METHOD_OVERRIDE");
                ensure!(
                    !still_broken,
                    "configured Aerial Hell Invoker patch did not resolve FINAL_METHOD_OVERRIDE"
                );
            }
        }
        if !staged_patches.is_empty() {
            ensure!(
                !prepared["findings"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .any(|f| f["start_blocker"] == true),
                "unrelated confirmed startup blocker remains in staged instance; isolate the patch or resolve blockers first"
            );
        }
        report["dynamic"] = runtime(
            &instance,
            &root,
            &mods,
            &staged_patches,
            staged_fixture.as_deref(),
            wall_seconds,
        )?;
        Ok(())
    })();
    let after = production_hashes(&instance);
    let unchanged = after.as_ref().is_ok_and(|hashes| hashes == &before);
    let changed = after.as_ref().ok().map(|after| {
        before
            .keys()
            .chain(after.keys())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .filter(|key| before.get(*key) != after.get(*key))
            .collect::<Vec<_>>()
    });
    report["production_integrity"] =
        json!({"files_before":before.len(),"unchanged":unchanged,"changed":changed});
    report["state"] = if result.is_err() {
        "BLOCKED_OR_FAILED"
    } else {
        "COMPLETED_NOT_QUALIFIED"
    }
    .into();
    if let Err(error) = result {
        report["failure"] = format!("{error:#}").into();
    }
    if let Err(error) = after {
        report["integrity_error"] = format!("{error:#}").into();
    }
    report["exit_code"] = if !unchanged
        || matches!(
            report["dynamic"]["state"].as_str(),
            Some("LINKAGE_OR_VERIFICATION_ERROR_OBSERVED" | "RUNTIME_CRASH_OBSERVED")
        ) {
        1
    } else {
        2
    }
    .into();
    let mut file = File::create_new(root.join("report.json"))?;
    serde_json::to_writer_pretty(&mut file, &report)?;
    file.write_all(b"\n")?;
    Ok(report)
}

pub fn repair_validate(
    id: &str,
    instance: &Path,
    patch: Option<&Path>,
    approved: bool,
) -> Result<Value> {
    if id != PATCH_ID_EMI
        && id != PATCH_ID_AERIAL
        && id != PATCH_ID_GRAVEYARD_LIGHT
        && id != PATCH_ID_SOPH_FLUID
    {
        return Ok(
            json!({"schema":SCHEMA,"patch_id":id,"state":"PLAN_ONLY","exit_code":2,
            "reason":"no runtime-qualified executable repair recipe for this ID"}),
        );
    }
    let patch = patch.context("--artifact is required for the hash-bound patch ID")?;
    let evidence = mcpreflight_repair::verify(patch)?;
    if !approved {
        return Ok(
            json!({"schema":SCHEMA,"patch_id":id,"state":"STATIC_ARTIFACT_VERIFIED",
            "artifact":evidence,"dynamic":{"state":"NOT_AUTHORIZED"},"exit_code":2}),
        );
    }
    run(instance, true, true, &[patch.to_path_buf()], None, None)
}

pub fn report(id: &str) -> Result<Value> {
    ensure!(
        id.starts_with("run-")
            && id.len() <= 96
            && id.len() > 4
            && id
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-'),
        "invalid run ID"
    );
    let base = state_root()?.canonicalize()?;
    let path = base.join(id).join("report.json").canonicalize()?;
    ensure!(path.starts_with(&base), "report escapes validation state");
    let value = read_data(&path)?;
    if value["run_id"] != id || value["schema"] != SCHEMA {
        bail!("invalid persisted runtime report");
    }
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runtime_crash_classifier_detects_entrypoint_exceptions() {
        let sample = "\
[18:39:34] [Render thread/ERROR]: java.lang.RuntimeException: Could not execute entrypoint stage 'client' due to errors, provided by 'pfm'\n\
Caused by: java.lang.IllegalArgumentException: Cannot get property BooleanProperty{name=smoldering} as it does not exist\n\
#@!@# Game crashed! Crash report saved to: #@!@# /stage/game/crash-reports/crash.txt\n";
        let markers = classify_runtime_crashes(sample);
        assert_eq!(markers.len(), 3);
        assert!(classify_runtime_crashes("[INFO] Loading Minecraft 26.3\n").is_empty());
    }
}
