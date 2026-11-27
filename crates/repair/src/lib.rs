//! Hash-bound repair planning and artifact generation. The instance is never a destination.
use anyhow::{Context, Result, bail, ensure};
use mcpreflight_instance::Instance;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Cursor, Read, Write},
    path::{Path, PathBuf},
};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

const EMI_ID: &str = "ENTRYPOINT_CLASS_ABSENT";
const EMI_MOD: &str = "reliable_gliders";
const EMI_CLASS: &str = "com.evandev.reliable_gliders.compat.emi.ReliableGlidersEmiPlugin";
const EMI_SHA256: &str = "18959ca600fa26aaecb6e2db70cba3843070f72c1d19feff23c1e75d3fca2312";
const LICENSE: &str = "LICENSE_Reliable Gliders";

const FINAL_ID: &str = "FINAL_METHOD_OVERRIDE";
const AERIAL_MOD: &str = "aerialhell";
const AERIAL_PATCH_ID: &str = "aerialhell-graveyard-invoker";
const AERIAL_SHA256: &str = "e88d331981e3700e1f7b1acbc1a91b0d60f2c0a4bfced6c4a2652539b9daf8f1";
const AERIAL_TWEAKER: &str = "aerialhell.classtweaker";
const AERIAL_MIXINS: &str = "aerialhell.mixins.json";
const AERIAL_SHADOW_TROLL: &str =
    "fr/factionbedrock/aerialhell/Entity/Monster/Shadow/ShadowTrollEntity.class";
const AERIAL_INVOKER_CLASS: &str = "fr/factionbedrock/aerialhell/Mixin/MobSunBurnInvoker.class";
const AERIAL_WIDENING_LINE: &str =
    "accessible method net/minecraft/world/entity/Mob isSunBurnTick ()Z";

const SMOLDERING_ID: &str = "GRAVEYARD_SMOLDERING_LIGHT";
const GRAVEYARD_MOD: &str = "graveyard";
const GRAVEYARD_PATCH_ID: &str = "graveyard-smoldering-light-guard";
const GRAVEYARD_SHA256: &str = "9da9acf4745db3c7ff326190b35cc31a3d947a856a442962c2f376d963f3ee3f";
const GRAVEYARD_SMOLDERING_CLASS: &str = "com/lion/graveyard/blocks/SmolderingWood.class";

const SOPH_ID: &str = "SOPHISTICATED_FLUID_CONFIG";
const SOPH_MOD: &str = "sophisticatedbackpacks";
const SOPH_PATCH_ID: &str = "sophisticatedbackpacks-fluid-config-guard";
const SOPH_SHA256: &str = "d8a1997c4620d4ad1844128d954a188b94500144908de4e2bc3c12207df2eba3";
const SOPH_MODITEMS_CLASS: &str = "net/p3pp3rf1y/sophisticatedbackpacks/init/ModItems.class";

struct Recipe {
    id: &'static str,
    strategy: &'static str,
    preconditions: &'static [&'static str],
    diff: &'static [&'static str],
    effect: &'static str,
    risks: &'static [&'static str],
    license: &'static str,
}

const RECIPES: &[Recipe] = &[
    Recipe {
        id: "FINAL_METHOD_OVERRIDE",
        strategy: "aerialhell-private-invoker-candidate",
        preconditions: &[
            "Mob.isSunBurnTick()Z is private before Fabric transforms",
            "Verify all Aerial Hell invoke sites and successful Mixin application",
            "Verify preservation of both mods' day/night entity behavior",
        ],
        diff: &[
            "Remove the exact accessible Mob.isSunBurnTick()Z directive",
            "Add Mob interface Mixin @Invoker(\"isSunBurnTick\") with a distinct bridge name",
            "ShadowTrollEntity.aiStep: replace inherited invokevirtual with cast and invokeinterface bridge",
            "Keep Graveyard's implementation and its own call site",
        ],
        effect: "Expose the vanilla private body through a separate method without making it inherited and final",
        risks: &[
            "Mixin configuration, access and dispatch are unverified against the transformed runtime",
            "World/behavior validation and license obligations must be reviewed before building",
        ],
        license: "Aerial Hell declares CC BY-NC-SA 4.0. Graveyard declares GPL-3.0-only. No modified binaries emitted.",
    },
    Recipe {
        id: EMI_ID,
        strategy: "remove-dead-optional-emi-declaration",
        preconditions: &[
            "Exact known Reliable Gliders archive SHA-256",
            "The sole default EMI entrypoint class is absent from the selected bytecode",
            "An embedded MIT notice is present and the archive is unsigned",
        ],
        diff: &[
            "fabric.mod.json: remove /entrypoints/emi only",
            "Classfile bytes: unchanged",
        ],
        effect: "Fabric stops advertising the absent EMI plugin; gameplay entrypoints and assets are preserved",
        risks: &[
            "This is an optional integration mitigation; it does not recreate an EMI plugin",
            "Test EMI recipe presentation and gliding behavior in an approved separate instance",
        ],
        license: "MIT notice and all existing archive entries are preserved except fabric.mod.json.",
    },
    Recipe {
        id: "METHOD_DESCRIPTOR_MISMATCH",
        strategy: "datasync-26.3-authlib-candidate",
        preconditions: &[
            "Identify the exact nested DataSync archive, selected game and authlib provider",
            "Prove receiver types, affected member references, exceptional control flow and behavior",
            "Obtain appropriate source/redistribution permission or a publisher build",
        ],
        diff: &[
            "SessionStore.login: Services.sessionService return MinecraftSessionService -> SessionService",
            "Call-site interface owner MinecraftSessionService.joinServer -> SessionService.joinServer",
            "Recompute and verify stack-map frames and all dependent call sites before release",
        ],
        effect: "Target the real 26.3 Services API while retaining the authentication flow",
        risks: &[
            "An equal joinServer descriptor does not establish end-to-end service or exception equivalence",
            "No authentication request is performed by preflight",
        ],
        license: "Linked DataSync license reserves rights. No modified original bytes or nested JAR emitted.",
    },
    Recipe {
        id: SMOLDERING_ID,
        strategy: "graveyard-smoldering-light-optional-guard",
        preconditions: &[
            "Exact known Graveyard 4.0.0+mc26.3 archive SHA-256",
            "SmolderingWood.light(BlockState)I unconditionally calls getValue(SMOLDERING)",
            "Embedded GPL-3.0-only LICENSE is preserved and archive is unsigned",
        ],
        diff: &[
            "SmolderingWood.light(BlockState)I: state.getValue(SMOLDERING) -> state.getOptionalValue(SMOLDERING).orElse(false)",
            "All other Graveyard classes (including HostileGraveyardEntity) remain byte-identical",
        ],
        effect: "Preserves light=3 for SMOLDERING=true and light=0 for SMOLDERING=false while preventing IllegalArgumentException when PFM HerringbonePlankBlock copies SmolderingWood properties",
        risks: &[
            "Validate SmolderingWood (true/false), HerringbonePlankBlock, placement, light emission, and save/reload in isolated sandbox",
        ],
        license: "Graveyard declares GPL-3.0-only (embedded LICENSE preserved). Local personal adaptation only; do not redistribute without GPL-3.0 source compliance.",
    },
    Recipe {
        id: SOPH_ID,
        strategy: "sophisticatedbackpacks-server-config-loaded-guard",
        preconditions: &[
            "Exact known Sophisticated Backpacks 3.24.1.3-fabric-26.3 archive SHA-256",
            "ModItems.lambda$registerCapabilities$2 reads Config.SERVER.itemFluidHandlerEnabled before checking Config.SERVER_SPEC.isLoaded()",
            "Embedded GPL-3.0 LICENSE is preserved and archive is unsigned",
        ],
        diff: &[
            "ModItems.lambda$registerCapabilities$2: guard with if (!Config.SERVER_SPEC.isLoaded()) return null;",
            "All other Sophisticated Backpacks classes remain byte-identical",
        ],
        effect: "Prevents IllegalStateException during pre-world recipe loading (e.g. RebornCore FluidContainerIngredient) while preserving runtime fluid handler behavior once server config is loaded",
        risks: &[
            "Validate full world creation, save/reload, and runtime behavior in isolated sandbox",
        ],
        license: "Sophisticated Backpacks declares GPL-3.0 (embedded LICENSE preserved). Local personal adaptation only.",
    },
];

fn recipe(id: &str) -> Result<&'static Recipe> {
    RECIPES
        .iter()
        .find(|r| r.id == id)
        .with_context(|| format!("unknown repair finding: {id}"))
}

pub fn explain(id: &str) -> Result<Value> {
    let r = recipe(id)?;
    Ok(
        json!({"finding_id":r.id, "strategy":r.strategy, "preconditions":r.preconditions,
        "proposed_diff":r.diff, "expected_effect":r.effect, "risks":r.risks, "license":r.license,
        "rollback":"Keep the original archive at its recorded SHA-256. Discard the separate artifact.",
        "build_policy":if id==EMI_ID {"exact-signed-off-metadata-recipe"} else if id==FINAL_ID || id==SMOLDERING_ID || id==SOPH_ID {"local-non-redistributable-adaptation-recipe"} else {"PLAN_ONLY"}}),
    )
}

fn engine_input(path: &Path) -> Result<(Instance, Value)> {
    Ok((
        Instance::load(path)?,
        mcpreflight_orchestration::scan(path)?,
    ))
}

fn relevant<'a>(report: &'a Value, id: &str) -> Vec<&'a Value> {
    report["findings"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|f| f["code"] == id)
        .collect()
}

pub fn plan(path: &Path) -> Result<Value> {
    let (_, report) = engine_input(path)?;
    let mut plans = Vec::new();
    for r in RECIPES {
        let mut candidate = explain(r.id)?;
        candidate["findings"] = json!(relevant(&report, r.id));
        if r.id == "METHOD_DESCRIPTOR_MISMATCH" {
            candidate["references"] = json!(
                report["reference_evidence"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|record| record["owner"] == "net/minecraft/server/Services"
                        && record["member"] == "sessionService"
                        && record["cause"] == "MISSING_METHOD")
                    .collect::<Vec<_>>()
            );
        }
        plans.push(candidate);
    }
    Ok(
        json!({"schema":"mcpreflight-repair-plan/v1","input_sha256":report["input_sha256"],"plans":plans}),
    )
}

fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn transform(original: &[u8]) -> Result<(Vec<u8>, Value)> {
    ensure!(
        digest(original) == EMI_SHA256,
        "unqualified Reliable Gliders archive hash"
    );
    let mut jar = ZipArchive::new(Cursor::new(original))?;
    let mut entries = std::collections::BTreeMap::new();
    for index in 0..jar.len() {
        let mut entry = jar.by_index(index)?;
        let name = entry.name().to_owned();
        let upper = name.to_ascii_uppercase();
        ensure!(
            !(upper.starts_with("META-INF/")
                && [".SF", ".RSA", ".DSA", ".EC"]
                    .iter()
                    .any(|ext| upper.ends_with(ext))),
            "signed archives require publisher intervention"
        );
        ensure!(entry.enclosed_name().is_some(), "invalid ZIP entry name");
        let mut contents = Vec::new();
        entry.read_to_end(&mut contents)?;
        ensure!(
            entries.insert(name, (entry.is_dir(), contents)).is_none(),
            "duplicate ZIP entry"
        );
    }
    ensure!(
        entries
            .get(LICENSE)
            .is_some_and(|(_, bytes)| bytes.starts_with(b"MIT License")),
        "embedded reviewed MIT notice missing"
    );
    ensure!(
        !entries.contains_key(&format!("{}.class", EMI_CLASS.replace('.', "/"))),
        "EMI plugin class unexpectedly present"
    );
    let (_, metadata) = entries
        .get_mut("fabric.mod.json")
        .context("missing Fabric metadata")?;
    let mut document: Value = serde_json::from_slice(metadata)?;
    ensure!(
        document["id"] == EMI_MOD
            && document["version"] == "2.1.1+26.3"
            && document["license"] == "MIT",
        "unqualified mod metadata"
    );
    let entrypoints = document["entrypoints"]
        .as_object_mut()
        .context("entrypoints missing")?;
    ensure!(
        entrypoints.get("emi") == Some(&json!([EMI_CLASS])),
        "EMI declaration differs from recipe"
    );
    entrypoints.remove("emi");
    *metadata = serde_json::to_vec_pretty(&document)?;
    metadata.push(b'\n');

    // Fixed ZIP defaults, order and compression produce repeatable local artifacts.
    let mut destination = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    for (name, (directory, bytes)) in &entries {
        if *directory {
            destination.add_directory(name, options)?;
        } else {
            destination.start_file(name, options)?;
            destination.write_all(bytes)?;
        }
    }
    let patched = destination.finish()?.into_inner();
    let class_entries = entries
        .keys()
        .filter(|name| name.ends_with(".class"))
        .count();
    Ok((
        patched,
        json!({"class_entries_unchanged":class_entries,"bytecode_diff":[],
        "metadata_diff":[{"op":"remove","path":"/entrypoints/emi","old":[EMI_CLASS]}],
        "jvm_verification":"No bytecode delta. Runtime JVM verification is outside this artifact verification."}),
    ))
}

fn safe_output(path: &Path, instance: &Instance) -> Result<PathBuf> {
    let path = std::path::absolute(path)?;
    ensure!(
        !path
            .components()
            .any(|part| part == std::path::Component::ParentDir),
        "output path may not contain parent traversal; use a canonical absolute destination"
    );
    if let Some(ancestor) = path.ancestors().find(|p| p.exists()) {
        let resolved = ancestor.canonicalize()?.join(path.strip_prefix(ancestor)?);
        ensure!(
            !resolved.starts_with(instance.root.canonicalize()?)
                && !resolved.starts_with(instance.prism_root.canonicalize()?),
            "repair output must be outside the production instance"
        );
        return Ok(resolved);
    }
    bail!("output has no existing parent")
}

fn components_home() -> Result<PathBuf> {
    let binary = std::env::current_exe()?.canonicalize()?;
    let project = binary
        .ancestors()
        .nth(3)
        .context("expected a project-installed binary")?;
    let home = project.join(".components");
    ensure!(
        home.join("repair/AerialHellInvokerPatch.class").is_file()
            && home
                .join("repair/GraveyardSmolderingLightPatch.class")
                .is_file()
            && home
                .join("repair/SophisticatedFluidConfigPatch.class")
                .is_file()
            && home.join("jars/asm-9.10.1.jar").is_file(),
        "repair ASM helper missing; run install.sh"
    );
    Ok(home)
}

fn find_java() -> Result<PathBuf> {
    std::env::var_os("PATH")
        .into_iter()
        .flat_map(|value| std::env::split_paths(&value).collect::<Vec<_>>())
        .map(|directory| directory.join("java"))
        .find(|path| path.is_file())
        .context("Java executable is not on PATH")
}

fn transform_aerialhell(original: &[u8], java: &Path) -> Result<(Vec<u8>, Value)> {
    ensure!(
        digest(original) == AERIAL_SHA256,
        "unqualified Aerial Hell archive hash"
    );
    let mut jar = ZipArchive::new(Cursor::new(original))?;
    let mut entries = std::collections::BTreeMap::new();
    for index in 0..jar.len() {
        let mut entry = jar.by_index(index)?;
        let name = entry.name().to_owned();
        let upper = name.to_ascii_uppercase();
        ensure!(
            !(upper.starts_with("META-INF/")
                && [".SF", ".RSA", ".DSA", ".EC"]
                    .iter()
                    .any(|ext| upper.ends_with(ext))),
            "signed archives require publisher intervention"
        );
        ensure!(entry.enclosed_name().is_some(), "invalid ZIP entry name");
        let mut contents = Vec::new();
        entry.read_to_end(&mut contents)?;
        ensure!(
            entries.insert(name, (entry.is_dir(), contents)).is_none(),
            "duplicate ZIP entry"
        );
    }
    ensure!(
        !entries.contains_key(AERIAL_INVOKER_CLASS),
        "MobSunBurnInvoker class unexpectedly present"
    );
    let fmj: Value = serde_json::from_slice(
        &entries
            .get("fabric.mod.json")
            .context("missing Fabric metadata")?
            .1,
    )?;
    ensure!(
        fmj["id"] == AERIAL_MOD && fmj["version"] == "0.7.9",
        "unqualified Aerial Hell metadata"
    );

    // 1. Remove ONLY the single problematic Mob.isSunBurnTick widening line from aerialhell.classtweaker.
    let (_, tweaker_bytes) = entries
        .get_mut(AERIAL_TWEAKER)
        .context("missing aerialhell.classtweaker")?;
    let tweaker_text = String::from_utf8(tweaker_bytes.clone())?;
    let mut removed = 0usize;
    let mut new_tweaker = String::with_capacity(tweaker_text.len());
    for segment in tweaker_text.split_inclusive('\n') {
        let trimmed = segment.trim_end_matches(&['\r', '\n'][..]);
        if trimmed == AERIAL_WIDENING_LINE {
            removed += 1;
            continue;
        }
        new_tweaker.push_str(segment);
    }
    ensure!(
        removed == 1,
        "expected exactly 1 Mob.isSunBurnTick widening directive, found {removed}"
    );
    *tweaker_bytes = new_tweaker.into_bytes();

    // 2. Register MobSunBurnInvoker in aerialhell.mixins.json.
    let (_, mixins_bytes) = entries
        .get_mut(AERIAL_MIXINS)
        .context("missing aerialhell.mixins.json")?;
    let mut mixins_doc: Value = serde_json::from_slice(mixins_bytes)?;
    let mixins_arr = mixins_doc["mixins"]
        .as_array_mut()
        .context("aerialhell.mixins.json missing mixins array")?;
    ensure!(
        !mixins_arr.iter().any(|v| v == "MobSunBurnInvoker"),
        "MobSunBurnInvoker already registered"
    );
    mixins_arr.push(json!("MobSunBurnInvoker"));
    *mixins_bytes = serde_json::to_vec_pretty(&mixins_doc)?;
    mixins_bytes.push(b'\n');

    // 3. Transform ShadowTrollEntity.class and emit deterministic MobSunBurnInvoker.class via ASM.
    let shadow_in = entries
        .get(AERIAL_SHADOW_TROLL)
        .context("missing ShadowTrollEntity.class")?
        .1
        .clone();
    let scratch = tempfile::tempdir_in("/tmp")?;
    let in_path = scratch.path().join("ShadowTrollEntity.in.class");
    let out_path = scratch.path().join("ShadowTrollEntity.out.class");
    let invoker_path = scratch.path().join("MobSunBurnInvoker.class");
    fs::write(&in_path, &shadow_in)?;
    let components = components_home()?;
    let cp = format!(
        "{}:{}",
        components.join("repair").display(),
        components.join("jars/asm-9.10.1.jar").display()
    );
    let output = std::process::Command::new(java)
        .args(["-cp", &cp, "AerialHellInvokerPatch"])
        .arg(&in_path)
        .arg(&out_path)
        .arg(&invoker_path)
        .output()
        .context("running AerialHellInvokerPatch ASM helper")?;
    ensure!(
        output.status.success(),
        "AerialHellInvokerPatch failed: {}",
        String::from_utf8_lossy(&output.stderr).trim()
    );
    let shadow_out = fs::read(&out_path)?;
    let invoker_bytes = fs::read(&invoker_path)?;
    let shadow_before_sha = digest(&shadow_in);
    let shadow_after_sha = digest(&shadow_out);
    let invoker_sha = digest(&invoker_bytes);
    entries.get_mut(AERIAL_SHADOW_TROLL).unwrap().1 = shadow_out;
    entries.insert(AERIAL_INVOKER_CLASS.to_owned(), (false, invoker_bytes));

    // Deterministic ZIP output.
    let mut destination = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for (name, (directory, bytes)) in &entries {
        if *directory {
            destination.add_directory(name, options)?;
        } else {
            destination.start_file(name, options)?;
            destination.write_all(bytes)?;
        }
    }
    let patched = destination.finish()?.into_inner();
    let total_classes = entries.keys().filter(|n| n.ends_with(".class")).count();
    Ok((
        patched,
        json!({
            "class_entries_unchanged": total_classes.saturating_sub(2),
            "added_classes": [AERIAL_INVOKER_CLASS],
            "added_class_sha256": invoker_sha,
            "modified_classes": [AERIAL_SHADOW_TROLL],
            "shadow_troll_sha256_before": shadow_before_sha,
            "shadow_troll_sha256_after": shadow_after_sha,
            "classtweaker_diff": [{"op": "remove_line", "file": AERIAL_TWEAKER, "line": AERIAL_WIDENING_LINE}],
            "mixins_diff": [{"op": "append", "file": AERIAL_MIXINS, "path": "/mixins", "value": "MobSunBurnInvoker"}],
            "bytecode_diff": [{
                "class": AERIAL_SHADOW_TROLL,
                "method": "aiStep()V",
                "replace": "INVOKEVIRTUAL ShadowTrollEntity.isSunBurnTick()Z",
                "with": "CHECKCAST MobSunBurnInvoker + INVOKEINTERFACE MobSunBurnInvoker.mcpreflight$invokeVanillaSunBurnTick()Z"
            }],
            "distribution": "LOCAL_NON_REDISTRIBUTABLE_ONLY",
            "license_notice": "Aerial Hell declares CC BY-NC-SA 4.0. Local personal adaptation only; do not redistribute."
        }),
    ))
}

fn transform_graveyard_smoldering(original: &[u8], java: &Path) -> Result<(Vec<u8>, Value)> {
    ensure!(
        digest(original) == GRAVEYARD_SHA256,
        "unqualified Graveyard archive hash"
    );
    let mut jar = ZipArchive::new(Cursor::new(original))?;
    let mut entries = std::collections::BTreeMap::new();
    for index in 0..jar.len() {
        let mut entry = jar.by_index(index)?;
        let name = entry.name().to_owned();
        let upper = name.to_ascii_uppercase();
        ensure!(
            !(upper.starts_with("META-INF/")
                && [".SF", ".RSA", ".DSA", ".EC"]
                    .iter()
                    .any(|ext| upper.ends_with(ext))),
            "signed archives require publisher intervention"
        );
        ensure!(entry.enclosed_name().is_some(), "invalid ZIP entry name");
        let mut contents = Vec::new();
        entry.read_to_end(&mut contents)?;
        ensure!(
            entries.insert(name, (entry.is_dir(), contents)).is_none(),
            "duplicate ZIP entry"
        );
    }
    ensure!(
        entries.get("LICENSE").is_some_and(
            |(_, bytes)| String::from_utf8_lossy(bytes).contains("GNU GENERAL PUBLIC LICENSE")
        ),
        "embedded GPL-3.0 LICENSE missing"
    );
    let fmj: Value = serde_json::from_slice(
        &entries
            .get("fabric.mod.json")
            .context("missing Fabric metadata")?
            .1,
    )?;
    ensure!(
        fmj["id"] == GRAVEYARD_MOD && fmj["version"] == "4.0.0+mc26.3",
        "unqualified Graveyard metadata"
    );

    let smoldering_in = entries
        .get(GRAVEYARD_SMOLDERING_CLASS)
        .context("missing SmolderingWood.class")?
        .1
        .clone();
    let scratch = tempfile::tempdir_in("/tmp")?;
    let in_path = scratch.path().join("SmolderingWood.in.class");
    let out_path = scratch.path().join("SmolderingWood.out.class");
    fs::write(&in_path, &smoldering_in)?;
    let components = components_home()?;
    let cp = format!(
        "{}:{}",
        components.join("repair").display(),
        components.join("jars/asm-9.10.1.jar").display()
    );
    let output = std::process::Command::new(java)
        .args(["-cp", &cp, "GraveyardSmolderingLightPatch"])
        .arg(&in_path)
        .arg(&out_path)
        .output()
        .context("running GraveyardSmolderingLightPatch ASM helper")?;
    ensure!(
        output.status.success(),
        "GraveyardSmolderingLightPatch failed: {}",
        String::from_utf8_lossy(&output.stderr).trim()
    );
    let smoldering_out = fs::read(&out_path)?;
    let before_sha = digest(&smoldering_in);
    let after_sha = digest(&smoldering_out);
    entries.get_mut(GRAVEYARD_SMOLDERING_CLASS).unwrap().1 = smoldering_out;

    let mut destination = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for (name, (directory, bytes)) in &entries {
        if *directory {
            destination.add_directory(name, options)?;
        } else {
            destination.start_file(name, options)?;
            destination.write_all(bytes)?;
        }
    }
    let patched = destination.finish()?.into_inner();
    let total_classes = entries.keys().filter(|n| n.ends_with(".class")).count();
    Ok((
        patched,
        json!({
            "class_entries_unchanged": total_classes.saturating_sub(1),
            "modified_classes": [GRAVEYARD_SMOLDERING_CLASS],
            "smoldering_wood_sha256_before": before_sha,
            "smoldering_wood_sha256_after": after_sha,
            "bytecode_diff": [{
                "class": GRAVEYARD_SMOLDERING_CLASS,
                "method": "light(Lnet/minecraft/world/level/block/state/BlockState;)I",
                "replace": "state.getValue(SMOLDERING) ? 3 : 0",
                "with": "state.getOptionalValue(SMOLDERING).orElse(false) ? 3 : 0"
            }],
            "distribution": "LOCAL_NON_REDISTRIBUTABLE_ONLY",
            "license_notice": "Graveyard declares GPL-3.0-only (embedded LICENSE preserved). Local personal adaptation only."
        }),
    ))
}

fn transform_sophisticated_fluid(original: &[u8], java: &Path) -> Result<(Vec<u8>, Value)> {
    ensure!(
        digest(original) == SOPH_SHA256,
        "unqualified Sophisticated Backpacks archive hash"
    );
    let mut jar = ZipArchive::new(Cursor::new(original))?;
    let mut entries = std::collections::BTreeMap::new();
    for index in 0..jar.len() {
        let mut entry = jar.by_index(index)?;
        let name = entry.name().to_owned();
        let upper = name.to_ascii_uppercase();
        ensure!(
            !(upper.starts_with("META-INF/")
                && [".SF", ".RSA", ".DSA", ".EC"]
                    .iter()
                    .any(|ext| upper.ends_with(ext))),
            "signed archives require publisher intervention"
        );
        ensure!(entry.enclosed_name().is_some(), "invalid ZIP entry name");
        let mut contents = Vec::new();
        entry.read_to_end(&mut contents)?;
        ensure!(
            entries.insert(name, (entry.is_dir(), contents)).is_none(),
            "duplicate ZIP entry"
        );
    }
    ensure!(
        entries.get("LICENSE").is_some_and(
            |(_, bytes)| String::from_utf8_lossy(bytes).contains("GNU GENERAL PUBLIC LICENSE")
        ),
        "embedded GPL-3.0 LICENSE missing"
    );
    let fmj: Value = serde_json::from_slice(
        &entries
            .get("fabric.mod.json")
            .context("missing Fabric metadata")?
            .1,
    )?;
    ensure!(
        fmj["id"] == SOPH_MOD && fmj["version"] == "3.24.1.3",
        "unqualified Sophisticated Backpacks metadata"
    );

    let moditems_in = entries
        .get(SOPH_MODITEMS_CLASS)
        .context("missing ModItems.class")?
        .1
        .clone();
    let scratch = tempfile::tempdir_in("/tmp")?;
    let in_path = scratch.path().join("ModItems.in.class");
    let out_path = scratch.path().join("ModItems.out.class");
    fs::write(&in_path, &moditems_in)?;
    let components = components_home()?;
    let cp = format!(
        "{}:{}",
        components.join("repair").display(),
        components.join("jars/asm-9.10.1.jar").display()
    );
    let output = std::process::Command::new(java)
        .args(["-cp", &cp, "SophisticatedFluidConfigPatch"])
        .arg(&in_path)
        .arg(&out_path)
        .output()
        .context("running SophisticatedFluidConfigPatch ASM helper")?;
    ensure!(
        output.status.success(),
        "SophisticatedFluidConfigPatch failed: {}",
        String::from_utf8_lossy(&output.stderr).trim()
    );
    let moditems_out = fs::read(&out_path)?;
    let before_sha = digest(&moditems_in);
    let after_sha = digest(&moditems_out);
    entries.get_mut(SOPH_MODITEMS_CLASS).unwrap().1 = moditems_out;

    let mut destination = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for (name, (directory, bytes)) in &entries {
        if *directory {
            destination.add_directory(name, options)?;
        } else {
            destination.start_file(name, options)?;
            destination.write_all(bytes)?;
        }
    }
    let patched = destination.finish()?.into_inner();
    let total_classes = entries.keys().filter(|n| n.ends_with(".class")).count();
    Ok((
        patched,
        json!({
            "class_entries_unchanged": total_classes.saturating_sub(1),
            "modified_classes": [SOPH_MODITEMS_CLASS],
            "mod_items_sha256_before": before_sha,
            "mod_items_sha256_after": after_sha,
            "bytecode_diff": [{
                "class": SOPH_MODITEMS_CLASS,
                "method": "lambda$registerCapabilities$2",
                "prepend": "if (!Config.SERVER_SPEC.isLoaded()) return null;"
            }],
            "distribution": "LOCAL_NON_REDISTRIBUTABLE_ONLY",
            "license_notice": "Sophisticated Backpacks declares GPL-3.0 (embedded LICENSE preserved). Local personal adaptation only."
        }),
    ))
}

pub fn build(id: &str, path: &Path, output: &Path, allow_local_adaptation: bool) -> Result<Value> {
    recipe(id)?;
    if id == EMI_ID {
        let (instance, report) = engine_input(path)?;
        let qualified = relevant(&report, id).into_iter().any(|finding| {
            let e = &finding["evidence"];
            e["mod"] == EMI_MOD
                && e["stage"] == "emi"
                && e["adapter"] == "default"
                && e["target"] == EMI_CLASS
                && e["present"] == false
        });
        ensure!(
            qualified,
            "expected missing optional EMI entrypoint was not reproduced"
        );
        let provider = report["selected_providers"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|p| p["id"] == EMI_MOD)
            .context("selected Reliable Gliders provider unavailable")?;
        let origins = provider["origins"]
            .as_array()
            .context("provider origin unavailable")?;
        ensure!(origins.len() == 1, "ambiguous selected provider");
        let original = PathBuf::from(origins[0].as_str().context("invalid provider origin")?)
            .canonicalize()?;
        ensure!(
            original.starts_with(instance.mods.canonicalize()?),
            "provider is outside mods directory"
        );
        let original_bytes = fs::read(&original)?;
        let (patched, delta) = transform(&original_bytes)?;
        let output = safe_output(output, &instance)?;
        fs::create_dir_all(&output)?;
        let destination = output.join("reliable-gliders-emi-mitigation");
        ensure!(!destination.exists(), "repair destination already exists");
        let scratch = tempfile::tempdir_in(&output)?;
        let manifest = json!({"schema":"mcpreflight-repair-artifact/v1","finding_id":id,
            "source":original,"source_sha256":EMI_SHA256,
            "patched_sha256":digest(&patched),"patched_file":"patched.jar",
            "delta":delta,"plan":explain(id)?});
        fs::write(scratch.path().join("patched.jar"), patched)?;
        fs::write(
            scratch.path().join("manifest.json"),
            serde_json::to_vec_pretty(&manifest)?,
        )?;
        let verified = verify(scratch.path())?;
        let stage = scratch.keep();
        if let Err(error) = fs::rename(&stage, &destination) {
            fs::remove_dir_all(stage)?;
            return Err(error.into());
        }
        return Ok(json!({"artifact":destination,"verification":verified}));
    }
    if id == FINAL_ID {
        ensure!(
            allow_local_adaptation,
            "{id} targets Aerial Hell (CC BY-NC-SA 4.0); pass --allow-local-adaptation to emit a local non-redistributable artifact"
        );
        let (instance, report) = engine_input(path)?;
        let qualified = relevant(&report, id).into_iter().any(|finding| {
            let e = &finding["evidence"];
            let causing = e["causality"]["causing_mods"]
                .as_array()
                .is_some_and(|arr| arr.iter().any(|v| v == AERIAL_MOD));
            causing
                && e["reference"]["owner"] == "net/minecraft/world/entity/Mob"
                && e["reference"]["member"]["name"] == "isSunBurnTick"
                && e["reference"]["member"]["descriptor"] == "()Z"
        });
        ensure!(
            qualified,
            "expected Aerial Hell / Graveyard FINAL_METHOD_OVERRIDE was not reproduced"
        );
        let provider = report["selected_providers"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|p| p["id"] == AERIAL_MOD)
            .context("selected Aerial Hell provider unavailable")?;
        let origins = provider["origins"]
            .as_array()
            .context("provider origin unavailable")?;
        ensure!(origins.len() == 1, "ambiguous selected provider");
        let original = PathBuf::from(origins[0].as_str().context("invalid provider origin")?)
            .canonicalize()?;
        ensure!(
            original.starts_with(instance.mods.canonicalize()?),
            "provider is outside mods directory"
        );
        let original_bytes = fs::read(&original)?;
        let (patched, delta) = transform_aerialhell(&original_bytes, &instance.java)?;
        let output = safe_output(output, &instance)?;
        fs::create_dir_all(&output)?;
        let destination = output.join(AERIAL_PATCH_ID);
        ensure!(!destination.exists(), "repair destination already exists");
        let scratch = tempfile::tempdir_in(&output)?;
        let manifest = json!({"schema":"mcpreflight-repair-artifact/v1","finding_id":id,
            "patch_id":AERIAL_PATCH_ID,
            "source":original,"source_sha256":AERIAL_SHA256,
            "patched_sha256":digest(&patched),"patched_file":"patched.jar",
            "delta":delta,"plan":explain(id)?});
        fs::write(scratch.path().join("patched.jar"), patched)?;
        fs::write(
            scratch.path().join("manifest.json"),
            serde_json::to_vec_pretty(&manifest)?,
        )?;
        let verified = verify(scratch.path())?;
        let stage = scratch.keep();
        if let Err(error) = fs::rename(&stage, &destination) {
            fs::remove_dir_all(stage)?;
            return Err(error.into());
        }
        return Ok(json!({"artifact":destination,"verification":verified}));
    }
    if id == SMOLDERING_ID {
        ensure!(
            allow_local_adaptation,
            "{id} targets Graveyard (GPL-3.0-only); pass --allow-local-adaptation to emit a local non-redistributable artifact"
        );
        let (instance, report) = engine_input(path)?;
        let provider = report["selected_providers"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|p| p["id"] == GRAVEYARD_MOD)
            .context("selected Graveyard provider unavailable")?;
        let origins = provider["origins"]
            .as_array()
            .context("provider origin unavailable")?;
        ensure!(origins.len() == 1, "ambiguous selected provider");
        let original = PathBuf::from(origins[0].as_str().context("invalid provider origin")?)
            .canonicalize()?;
        ensure!(
            original.starts_with(instance.mods.canonicalize()?),
            "provider is outside mods directory"
        );
        let original_bytes = fs::read(&original)?;
        let (patched, delta) = transform_graveyard_smoldering(&original_bytes, &instance.java)?;
        let output = safe_output(output, &instance)?;
        fs::create_dir_all(&output)?;
        let destination = output.join(GRAVEYARD_PATCH_ID);
        ensure!(!destination.exists(), "repair destination already exists");
        let scratch = tempfile::tempdir_in(&output)?;
        let manifest = json!({"schema":"mcpreflight-repair-artifact/v1","finding_id":id,
            "patch_id":GRAVEYARD_PATCH_ID,
            "source":original,"source_sha256":GRAVEYARD_SHA256,
            "patched_sha256":digest(&patched),"patched_file":"patched.jar",
            "delta":delta,"plan":explain(id)?});
        fs::write(scratch.path().join("patched.jar"), patched)?;
        fs::write(
            scratch.path().join("manifest.json"),
            serde_json::to_vec_pretty(&manifest)?,
        )?;
        let verified = verify(scratch.path())?;
        let stage = scratch.keep();
        if let Err(error) = fs::rename(&stage, &destination) {
            fs::remove_dir_all(stage)?;
            return Err(error.into());
        }
        return Ok(json!({"artifact":destination,"verification":verified}));
    }
    if id == SOPH_ID {
        ensure!(
            allow_local_adaptation,
            "{id} targets Sophisticated Backpacks (GPL-3.0); pass --allow-local-adaptation to emit a local non-redistributable artifact"
        );
        let (instance, report) = engine_input(path)?;
        let provider = report["selected_providers"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|p| p["id"] == SOPH_MOD)
            .context("selected Sophisticated Backpacks provider unavailable")?;
        let origins = provider["origins"]
            .as_array()
            .context("provider origin unavailable")?;
        ensure!(origins.len() == 1, "ambiguous selected provider");
        let original = PathBuf::from(origins[0].as_str().context("invalid provider origin")?)
            .canonicalize()?;
        ensure!(
            original.starts_with(instance.mods.canonicalize()?),
            "provider is outside mods directory"
        );
        let original_bytes = fs::read(&original)?;
        let (patched, delta) = transform_sophisticated_fluid(&original_bytes, &instance.java)?;
        let output = safe_output(output, &instance)?;
        fs::create_dir_all(&output)?;
        let destination = output.join(SOPH_PATCH_ID);
        ensure!(!destination.exists(), "repair destination already exists");
        let scratch = tempfile::tempdir_in(&output)?;
        let manifest = json!({"schema":"mcpreflight-repair-artifact/v1","finding_id":id,
            "patch_id":SOPH_PATCH_ID,
            "source":original,"source_sha256":SOPH_SHA256,
            "patched_sha256":digest(&patched),"patched_file":"patched.jar",
            "delta":delta,"plan":explain(id)?});
        fs::write(scratch.path().join("patched.jar"), patched)?;
        fs::write(
            scratch.path().join("manifest.json"),
            serde_json::to_vec_pretty(&manifest)?,
        )?;
        let verified = verify(scratch.path())?;
        let stage = scratch.keep();
        if let Err(error) = fs::rename(&stage, &destination) {
            fs::remove_dir_all(stage)?;
            return Err(error.into());
        }
        return Ok(json!({"artifact":destination,"verification":verified}));
    }
    bail!("{id} is PLAN_ONLY: semantic and/or redistribution prerequisites are not met");
}

pub fn verify(path: &Path) -> Result<Value> {
    let root = if path.join("manifest.json").is_file() {
        path.to_owned()
    } else if path
        .join("reliable-gliders-emi-mitigation/manifest.json")
        .is_file()
    {
        path.join("reliable-gliders-emi-mitigation")
    } else if path.join(AERIAL_PATCH_ID).join("manifest.json").is_file() {
        path.join(AERIAL_PATCH_ID)
    } else if path
        .join(GRAVEYARD_PATCH_ID)
        .join("manifest.json")
        .is_file()
    {
        path.join(GRAVEYARD_PATCH_ID)
    } else if path.join(SOPH_PATCH_ID).join("manifest.json").is_file() {
        path.join(SOPH_PATCH_ID)
    } else {
        path.join("reliable-gliders-emi-mitigation")
    };
    let manifest: Value = serde_json::from_slice(&fs::read(root.join("manifest.json"))?)?;
    ensure!(
        manifest["schema"] == "mcpreflight-repair-artifact/v1"
            && manifest["patched_file"] == "patched.jar",
        "unknown artifact contract"
    );
    let source = manifest["source"]
        .as_str()
        .context("manifest source missing")?;
    let finding_id = manifest["finding_id"]
        .as_str()
        .context("manifest finding_id missing")?;
    let actual = fs::read(root.join("patched.jar"))?;
    match finding_id {
        EMI_ID => {
            ensure!(
                manifest["source_sha256"] == EMI_SHA256,
                "unknown Reliable Gliders source hash"
            );
            let (expected, delta) = transform(&fs::read(source)?)?;
            ensure!(
                expected == actual
                    && manifest["patched_sha256"] == digest(&actual)
                    && manifest["delta"] == delta,
                "artifact or manifest does not match the deterministic approved delta"
            );
            ensure!(manifest["plan"] == explain(EMI_ID)?, "repair plan differs");
            Ok(
                json!({"state":"STATIC_METADATA_MITIGATION_VERIFIED","finding_id":EMI_ID,
                "source_sha256":EMI_SHA256,"patched_sha256":digest(&actual),"delta":delta,
                "runtime_verification":"pending isolated approval"}),
            )
        }
        FINAL_ID => {
            ensure!(
                manifest["source_sha256"] == AERIAL_SHA256,
                "unknown Aerial Hell source hash"
            );
            let java = find_java()?;
            let (expected, delta) = transform_aerialhell(&fs::read(source)?, &java)?;
            ensure!(
                expected == actual
                    && manifest["patched_sha256"] == digest(&actual)
                    && manifest["delta"] == delta,
                "artifact or manifest does not match the deterministic approved delta"
            );
            ensure!(
                manifest["plan"] == explain(FINAL_ID)?,
                "repair plan differs"
            );
            Ok(
                json!({"state":"STATIC_INVOKER_PATCH_VERIFIED","finding_id":FINAL_ID,
                "source_sha256":AERIAL_SHA256,"patched_sha256":digest(&actual),"delta":delta,
                "runtime_verification":"pending isolated approval"}),
            )
        }
        SMOLDERING_ID => {
            ensure!(
                manifest["source_sha256"] == GRAVEYARD_SHA256,
                "unknown Graveyard source hash"
            );
            let java = find_java()?;
            let (expected, delta) = transform_graveyard_smoldering(&fs::read(source)?, &java)?;
            ensure!(
                expected == actual
                    && manifest["patched_sha256"] == digest(&actual)
                    && manifest["delta"] == delta,
                "artifact or manifest does not match the deterministic approved delta"
            );
            ensure!(
                manifest["plan"] == explain(SMOLDERING_ID)?,
                "repair plan differs"
            );
            Ok(
                json!({"state":"STATIC_SMOLDERING_LIGHT_PATCH_VERIFIED","finding_id":SMOLDERING_ID,
                "source_sha256":GRAVEYARD_SHA256,"patched_sha256":digest(&actual),"delta":delta,
                "runtime_verification":"pending isolated approval"}),
            )
        }
        SOPH_ID => {
            ensure!(
                manifest["source_sha256"] == SOPH_SHA256,
                "unknown Sophisticated Backpacks source hash"
            );
            let java = find_java()?;
            let (expected, delta) = transform_sophisticated_fluid(&fs::read(source)?, &java)?;
            ensure!(
                expected == actual
                    && manifest["patched_sha256"] == digest(&actual)
                    && manifest["delta"] == delta,
                "artifact or manifest does not match the deterministic approved delta"
            );
            ensure!(manifest["plan"] == explain(SOPH_ID)?, "repair plan differs");
            Ok(
                json!({"state":"STATIC_FLUID_CONFIG_PATCH_VERIFIED","finding_id":SOPH_ID,
                "source_sha256":SOPH_SHA256,"patched_sha256":digest(&actual),"delta":delta,
                "runtime_verification":"pending isolated approval"}),
            )
        }
        other => bail!("unsupported artifact finding_id: {other}"),
    }
}
