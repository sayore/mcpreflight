use anyhow::{Context, Result, bail};
use mcpreflight_contracts::{Finding, Report};
use mcpreflight_instance::Instance;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const LOADER: &str = "0.20.1";
const INTERMED: &str = include_str!("../../../adapters/intermed/revision");
const UIKA: &str = include_str!("../../../adapters/uika/revision");

pub struct Components {
    home: PathBuf,
    intermed: PathBuf,
}

impl Components {
    pub fn locate() -> Result<Self> {
        let binary = env::current_exe()?.canonicalize()?;
        let project = binary
            .ancestors()
            .nth(3)
            .context("expected a project-installed binary")?;
        let home = project.join(".components");
        let intermed = home.join("intermed-target/release/intermed");
        let components = Self { home, intermed };
        for artifact in components.artifacts()? {
            if !artifact.is_file() {
                bail!(
                    "missing component artifact: {}. Run install.sh.",
                    artifact.display()
                );
            }
        }
        Ok(components)
    }

    fn artifacts(&self) -> Result<Vec<PathBuf>> {
        let mut result = vec![self.intermed.clone(), env::current_exe()?];
        for directory in ["fabric", "uika", "jars", "repair"] {
            for entry in fs::read_dir(self.home.join(directory))
                .context("run install.sh to provision components")?
            {
                let path = entry?.path();
                if path.is_file() {
                    result.push(path);
                }
            }
        }
        for path in [
            "fabric/FabricSnapshot.class",
            "uika/net/exoego/uika/cli/Main.class",
            "repair/AerialHellInvokerPatch.class",
            "repair/GraveyardSmolderingLightPatch.class",
            "repair/SophisticatedFluidConfigPatch.class",
        ] {
            if !self.home.join(path).is_file() {
                bail!("component missing: {path}");
            }
        }
        // The tool revisions are compiled into this binary. Installed Java classes are hashed
        // separately so modifying a component cannot reuse a stale report.
        for root in ["uika/net", "uika/META-INF"] {
            let mut dirs = vec![self.home.join(root)];
            while let Some(dir) = dirs.pop() {
                if !dir.is_dir() {
                    continue;
                }
                for entry in fs::read_dir(dir)? {
                    let path = entry?.path();
                    if path.is_dir() {
                        dirs.push(path);
                    } else {
                        result.push(path);
                    }
                }
            }
        }
        result.sort();
        result.dedup();
        Ok(result)
    }

    pub fn doctor(&self) -> String {
        format!(
            "mcpreflight components ready\nInterMed {}\nFabric Loader {LOADER}\nUika {}",
            INTERMED.trim(),
            UIKA.trim()
        )
    }
}

fn setting(name: &str, default: PathBuf) -> PathBuf {
    env::var_os(name).map_or(default, PathBuf::from)
}

fn cache_location(instance: &Instance) -> Result<PathBuf> {
    let home = PathBuf::from(env::var_os("HOME").context("HOME is not set")?);
    let cache = setting("XDG_CACHE_HOME", home.join(".cache")).join("mcpreflight");
    if !cache.is_absolute() {
        bail!("cache location must be absolute");
    }
    // Reject aliases into the instance before creating directories, including paths through symlinks.
    for candidate in cache.ancestors() {
        if candidate.exists() {
            let tail = cache.strip_prefix(candidate)?;
            let resolved = candidate.canonicalize()?.join(tail);
            let mut clean = PathBuf::new();
            for part in resolved.components() {
                match part {
                    std::path::Component::ParentDir => {
                        clean.pop();
                    }
                    std::path::Component::CurDir => {}
                    _ => clean.push(part.as_os_str()),
                }
            }
            if clean.starts_with(&instance.prism_root) || clean.starts_with(&instance.root) {
                bail!("cache may not reside inside the instance");
            }
            break;
        }
    }
    fs::create_dir_all(&cache)?;
    Ok(cache)
}

fn run(mut command: Command, scratch: &Path) -> Result<std::process::Output> {
    command.current_dir(scratch).stdin(Stdio::null());
    for name in [
        "JAVA_TOOL_OPTIONS",
        "JDK_JAVA_OPTIONS",
        "_JAVA_OPTIONS",
        "CLASSPATH",
    ] {
        command.env_remove(name);
    }
    for (name, _) in env::vars_os() {
        if name.to_string_lossy().starts_with("INTERMED_") {
            command.env_remove(name);
        }
    }
    command.output().context("running analysis component")
}

fn json_output(output: std::process::Output, component: &str) -> Result<Value> {
    if !output.status.success() {
        bail!(
            "{component} failed ({}): {}",
            output.status,
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }
    serde_json::from_slice(&output.stdout).with_context(|| format!("invalid {component} JSON"))
}

fn push(
    report: &mut Report,
    code: &str,
    status: &'static str,
    start_blocker: bool,
    detail: String,
    evidence: Value,
) {
    report.findings.push(Finding {
        code: code.into(),
        status,
        start_blocker,
        detail,
        evidence,
    });
}

fn strings(value: &Value) -> impl Iterator<Item = &str> {
    value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
}

fn analyze_intermed(
    instance: &Instance,
    components: &Components,
    scratch: &Path,
    cache: &Path,
) -> Result<Value> {
    let mut command = Command::new(&components.intermed);
    command
        .arg("doctor")
        .arg(&instance.mods)
        .args([
            "--json",
            "--exit-zero",
            "--core-rule-pack-only",
            "--mixin-level",
            "standard",
        ])
        .arg("--minecraft-jar")
        .arg(&instance.minecraft)
        .arg("--cache-dir")
        .arg(cache.join("intermed"))
        .env("XDG_CONFIG_HOME", scratch.join("intermed-config"));
    let value = json_output(run(command, scratch)?, "InterMed")?;
    // Retain diagnostics and omit performance timestamps and absolute scratch-local filenames.
    let diagnostics = value
        .get("diagnostics")
        .or_else(|| value.get("report").and_then(|r| r.get("diagnostics")))
        .or_else(|| value.get("findings"))
        .or_else(|| value.get("report").and_then(|r| r.get("findings")))
        .context("InterMed report did not contain its diagnostic collection")?;
    let mut projected: Vec<_> = diagnostics
        .as_array()
        .context("expected InterMed diagnostic array")?
        .iter()
        .map(|finding| {
            json!({
                "id": finding["id"],
                "category": finding["category"],
                "severity": finding["severity"],
                "title": finding["title"],
                "detail": finding["explanation"],
                "affected_components": finding["affected_components"],
                "evidence": finding["evidence_summary"],
                "status": "CONDITIONAL",
            })
        })
        .collect();
    projected.sort_by_cached_key(Value::to_string);
    projected.dedup();
    Ok(Value::Array(projected))
}

fn analyze_fabric(instance: &Instance, components: &Components, scratch: &Path) -> Result<Value> {
    let request = scratch.join("fabric-request.json");
    let response = scratch.join("fabric-response.json");
    fs::write(
        &request,
        serde_json::to_vec(&json!({
            "minecraft": instance.minecraft, "mods": instance.mods, "config": instance.config,
            "version": instance.version,
        }))?,
    )?;
    let classpath = env::join_paths([
        components.home.join("fabric"),
        components.home.join("jars/*"),
    ])?;
    let mut command = Command::new(&instance.java);
    command
        .args(["-cp"])
        .arg(classpath)
        .arg("FabricSnapshot")
        .arg(request)
        .arg(&response);
    let output = run(command, scratch)?;
    if !output.status.success() {
        bail!(
            "Fabric snapshot failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }
    Ok(serde_json::from_slice(&fs::read(response)?)?)
}

fn choices(report: &mut Report, snapshot: &Value) {
    report.analysis["fabric"] = json!({
        "candidates": snapshot["candidates"].as_array().map(Vec::len),
        "selected": snapshot["selected"].as_array().map(Vec::len),
        "bytecode_views": snapshot["views"].as_array().map(Vec::len),
        "class_tweakers": snapshot["tweakers"].as_array().map(Vec::len),
        "declared_mixins": snapshot["mixins"].as_array().map(Vec::len),
        "entrypoints": snapshot["entrypoints"].as_array().map(Vec::len),
    });
    let mut top: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for provider in snapshot["candidates"].as_array().into_iter().flatten() {
        let Some(id) = provider["id"].as_str() else {
            continue;
        };
        for path in strings(&provider["origins"]).filter(|p| !p.contains("!/")) {
            top.entry(id).or_default().insert(path);
        }
    }
    for (id, paths) in top.into_iter().filter(|(_, paths)| paths.len() > 1) {
        push(
            report,
            "DUPLICATE_MOD_ID",
            "CONFIRMED",
            false,
            format!("multiple root artifacts claim {id}"),
            json!({"id":id,"artifacts":paths}),
        );
    }
    report.selected_providers = snapshot.get("selected").cloned().unwrap_or(Value::Null);
    if let Some(error) = snapshot["resolution_error"].as_str() {
        push(
            report,
            "FABRIC_RESOLUTION_FAILURE",
            "CONFIRMED",
            true,
            error.into(),
            json!({}),
        );
    }
    if let Some(error) = snapshot["discovery_error"].as_str() {
        push(
            report,
            "FABRIC_DISCOVERY_FAILURE",
            "UNKNOWN",
            false,
            error.into(),
            json!({}),
        );
        report
            .coverage_gaps
            .push("Fabric discovery did not complete".into());
    }
    for entry in snapshot["entrypoints"].as_array().into_iter().flatten() {
        let code = if entry["present"] == false {
            "ENTRYPOINT_CLASS_ABSENT"
        } else if entry["memberPresent"] == false {
            "ENTRYPOINT_MEMBER_ABSENT"
        } else {
            continue;
        };
        let startup = matches!(
            entry["stage"].as_str(),
            Some("main" | "client" | "preLaunch")
        );
        let default = entry["adapter"] == "default";
        push(
            report,
            code,
            if startup && default {
                "CONFIRMED"
            } else {
                "CONDITIONAL"
            },
            startup && default,
            format!(
                "{} {} refers to {}",
                entry["mod"], entry["stage"], entry["target"]
            ),
            entry.clone(),
        );
    }
    for gap in strings(&snapshot["gaps"]) {
        report.coverage_gaps.push(gap.into());
    }
    if snapshot["mixins"].as_array().is_some_and(|a| !a.is_empty()) {
        push(
            report,
            "MIXIN_TRANSFORMATIONS_UNVERIFIED",
            "UNKNOWN",
            false,
            format!(
                "{} declared client/common mixin configurations were not applied",
                snapshot["mixins"].as_array().map_or(0, Vec::len)
            ),
            snapshot["mixins"].clone(),
        );
    }
}

fn known_crash(instance: &Instance, finding: &Value) -> Option<String> {
    let source = finding["source_class"].as_str()?.replace('/', ".");
    let owner = finding["reference"]["owner"].as_str()?.replace('/', ".");
    let member = finding["reference"]["member"]["name"].as_str()?;
    let descriptor = finding["reference"]["member"]["descriptor"].as_str()?;
    let signature = format!("class {source} overrides final method {owner}.{member}{descriptor}");
    for file in instance.crash_reports.iter().rev() {
        let Ok(log) = fs::read_to_string(file) else {
            continue;
        };
        if !log.contains(&format!("Minecraft Version: {}", instance.version)) {
            continue;
        }
        if let Some((line, _)) = log
            .lines()
            .enumerate()
            .find(|(_, s)| s.contains("IncompatibleClassChangeError:") && s.contains(&signature))
        {
            return Some(format!(
                "{}:{}",
                file.strip_prefix(&instance.root).ok()?.display(),
                line + 1
            ));
        }
    }
    None
}

fn analyze_uika(
    instance: &Instance,
    components: &Components,
    snapshot: &Value,
    scratch: &Path,
    report: &mut Report,
) -> Result<()> {
    let views = snapshot["views"]
        .as_array()
        .context("missing Fabric bytecode views")?;
    let mut command = Command::new(&instance.java);
    command
        .arg("-Dmcpreflight.unknown-only=true")
        .args([
            "-Duika.child=true",
            "-XX:+UseSerialGC",
            "-Xmn32m",
            "-XX:-UsePerfData",
        ])
        .arg("-cp")
        .arg(components.home.join("uika"))
        .args([
            "net.exoego.uika.cli.Main",
            "check",
            "--json",
            "--fail-on",
            "never",
        ]);
    let open = scratch.join("differential-open.jsonl");
    command.arg("--verdicts-json").arg(&open);
    let mut comparisons = 0;
    for (i, view) in views.iter().enumerate() {
        let original = view["original"]
            .as_str()
            .context("missing original bytecode view")?;
        let effective = view["effective"]
            .as_str()
            .context("missing effective bytecode view")?;
        if i == 0 || original != effective {
            command.args(["--old", original, "--new", effective]);
            comparisons += usize::from(original != effective);
        } else {
            command.args(["--app", original]);
        }
    }
    for library in &instance.libraries {
        command.arg("--classpath").arg(library);
    }
    if comparisons == 0 {
        report.analysis["uika"] = json!({"state":"no_changed_bytecode_views"});
        return analyze_absolute(instance, components, snapshot, scratch, None, report);
    }
    let value = json_output(run(command, scratch)?, "Uika")?;
    report.analysis["uika"] = json!({
        "state": "complete_differential_pass",
        "scanned_classes": value["scanned_classes"],
        "unknown_references": value["unknown_refs"],
        "violations": value["total"],
    });
    for warning in strings(&value["warnings"]) {
        report
            .coverage_gaps
            .push(warning.replace(&scratch.display().to_string(), "<scratch>"));
    }
    for mut violation in value["violations"]
        .as_array()
        .context("missing Uika violations")?
        .iter()
        .cloned()
    {
        let reason = violation["reason"].as_str().unwrap_or("linkage regression");
        let code = if reason == "method became final" {
            "FINAL_METHOD_OVERRIDE".to_owned()
        } else {
            reason.to_uppercase().replace(' ', "_")
        };
        let detail = format!(
            "{} → {}.{}{} ({reason})",
            violation["source_class"].as_str().unwrap_or("?"),
            violation["reference"]["owner"].as_str().unwrap_or("?"),
            violation["reference"]["member"]["name"]
                .as_str()
                .unwrap_or(""),
            violation["reference"]["member"]["descriptor"]
                .as_str()
                .unwrap_or("")
        );
        let crash = (code == "FINAL_METHOD_OVERRIDE")
            .then(|| known_crash(instance, &violation))
            .flatten();
        let confirmed = crash.is_some();
        if let Some(crash) = crash {
            violation["crash_evidence"] = crash.into();
        }
        let reference = violation["reference"].clone();
        let owner = reference["owner"].as_str().unwrap_or_default();
        let transformations: Vec<_> = snapshot["method_tweaks"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|rule| {
                rule["owner"]
                    .as_str()
                    .is_some_and(|n| n.replace('.', "/") == owner)
                    && rule["member"] == reference["member"]["name"]
                    && rule["descriptor"] == reference["member"]["descriptor"]
            })
            .cloned()
            .collect();
        if !transformations.is_empty() {
            violation["class_tweaker_evidence"] = transformations.clone().into();
        }
        if code == "FINAL_METHOD_OVERRIDE" {
            let flags = snapshot["method_flags"]
                .as_array()
                .into_iter()
                .flatten()
                .find(|change| {
                    change["owner"] == reference["owner"]
                        && change["member"] == reference["member"]["name"]
                        && change["descriptor"] == reference["member"]["descriptor"]
                })
                .cloned();
            let affected = snapshot["views"]
                .as_array()
                .into_iter()
                .flatten()
                .find(|view| {
                    view["original"] == violation["source"]
                        || view["effective"] == violation["source"]
                })
                .map(|v| v["provider"].clone());
            violation["causality"] = json!({
                "causing_mods": transformations.iter().filter_map(|rule| rule["mod"].as_str()).collect::<BTreeSet<_>>(),
                "affected_mod": affected,
                "original_symbol": reference,
                "access_flags": flags,
                "transformations": transformations,
                "jvm_error": "IncompatibleClassChangeError",
                "repair_candidates": [
                    "Qualify a publisher build of the affected mod that renames or removes the override.",
                    "Qualify a publisher build of the causing mod that avoids introducing a final inherited method while preserving its call sites.",
                    "In a separate test instance, isolate one of the mods after checking dependencies and world persistence."
                ],
            });
        }
        if let Some(source) = violation["source"].as_str() {
            violation["source"] = source
                .replace(&scratch.display().to_string(), "<scratch>")
                .into();
        }
        push(
            report,
            &code,
            if confirmed {
                "CONFIRMED"
            } else {
                "CONDITIONAL"
            },
            confirmed,
            detail,
            violation,
        );
    }
    analyze_absolute(instance, components, snapshot, scratch, Some(&open), report)
}

fn reference_disposition(row: &Value, snapshot: &Value) -> (&'static str, Option<String>) {
    let reason = row["cause"].as_str().unwrap_or("");
    if reason == "RESOLVES_IN_SCOPE" {
        return ("RESOLVES_SYMBOL", None);
    }
    if matches!(
        reason,
        "OPEN_SUPERTYPE" | "SIGNATURE_POLYMORPHIC_UNVERIFIED"
    ) {
        return ("UNKNOWN", None);
    }
    if row["semantics"]["mixin_candidates"]
        .as_array()
        .is_some_and(|candidates| !candidates.is_empty())
    {
        return ("MIXIN_PROVIDER_CANDIDATE", None);
    }
    if row["semantics"]["guarded_at_all_attributed_sites"] == true {
        return ("GUARDED_AT_ATTRIBUTED_SITES", None);
    }
    if reason == "MISSING_CLASS"
        && let Some(source) = row["source"]["id"].as_str()
        && let Some(owner) = row["owner"].as_str()
    {
        let tokens: BTreeSet<_> = owner.split('/').map(|p| p.to_ascii_lowercase()).collect();
        for dependency in strings(&snapshot["optional_dependencies"][source]) {
            if tokens.contains(dependency)
                && !snapshot["selected"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .any(|p| p["id"] == dependency)
            {
                return ("OPTIONAL_CANDIDATE", Some(dependency.to_owned()));
            }
        }
    }
    ("CONDITIONAL", None)
}

fn analyze_absolute(
    instance: &Instance,
    components: &Components,
    snapshot: &Value,
    scratch: &Path,
    open: Option<&Path>,
    report: &mut Report,
) -> Result<()> {
    let mut archives = Vec::new();
    let mut aliases = BTreeMap::new();
    for (i, view) in snapshot["views"]
        .as_array()
        .context("missing effective classpath")?
        .iter()
        .enumerate()
    {
        let provider = json!({"artifact":view["artifact"],"id":view["provider"]});
        for key in ["original", "effective"] {
            if let Some(path) = view[key].as_str() {
                aliases.insert(path, provider.clone());
            }
        }
        archives.push(json!({
            "path":view["effective"], "artifact":view["artifact"], "provider":view["provider"], "scan":i!=0,
            "mixinConfigs":view["mixinConfigs"]
        }));
    }
    for path in &instance.libraries {
        archives
            .push(json!({"path":path,"artifact":path,"provider":"runtime_library","scan":false}));
    }
    let request = scratch.join("absolute-request.json");
    let response = scratch.join("absolute.jsonl");
    fs::write(
        &request,
        serde_json::to_vec(&json!({"archives":archives,"differential":open,"aliases":aliases}))?,
    )?;
    let classpath =
        env::join_paths([components.home.join("uika"), components.home.join("jars/*")])?;
    let mut command = Command::new(&instance.java);
    command
        .arg("-cp")
        .arg(classpath)
        .arg("net.exoego.uika.cli.AbsoluteLinkage")
        .arg(request)
        .arg(&response);
    let output = run(command, scratch)?;
    if !output.status.success() {
        bail!(
            "absolute Uika pass failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }
    let mut groups: BTreeMap<_, u64> = BTreeMap::new();
    let mut evidence: BTreeMap<String, (Value, u64)> = BTreeMap::new();
    let mut open_observations = 0;
    for line in BufReader::new(fs::File::open(response)?).lines() {
        let mut row: Value = serde_json::from_str(&line?)?;
        if row["type"] == "summary" {
            for warning in strings(&row["warnings"]) {
                report
                    .coverage_gaps
                    .push(warning.replace(&scratch.display().to_string(), "<scratch>"));
            }
            report.analysis["absolute"] = json!({
                "classes":row["classes"],"checks":row["checks"],"unresolved":row["unresolved"],
                "provider_classes":row["provider_classes"], "state":"symbolic_scope_checked",
                "signature_polymorphic":row["signature_polymorphic"]
            });
            continue;
        }
        let (classification, dependency) = reference_disposition(&row, snapshot);
        open_observations += u64::from(row["type"] == "differential_open");
        row["classification"] = classification.into();
        if let Some(dependency) = dependency {
            row["optional_dependency"] = dependency.into();
        }
        let group = (
            row["type"].to_string(),
            row["cause"].to_string(),
            row["owner"].to_string(),
            row["provider"].to_string(),
            row["kind"].to_string(),
            classification,
        );
        *groups.entry(group).or_default() += 1;
        let entry = evidence.entry(row.to_string()).or_insert((row, 0));
        entry.1 += 1;
    }
    if report.analysis["absolute"].is_null() {
        bail!("absolute Uika pass emitted no summary");
    }
    if let Some(expected) = report.analysis["uika"]["unknown_references"].as_u64()
        && open_observations != expected
    {
        bail!(
            "open Uika evidence count differs: expected {expected}, observed {open_observations}"
        );
    }
    let parse = |value: String| serde_json::from_str::<Value>(&value).unwrap_or(Value::Null);
    report.analysis["reference_groups"] = groups.into_iter().map(|((mode,cause,owner,provider,kind,status),count)|
        json!({"mode":parse(mode),"cause":parse(cause),"owner":parse(owner),"provider":parse(provider),
               "kind":parse(kind),"classification":status,"occurrences":count})).collect();
    report.reference_evidence = evidence
        .into_values()
        .map(|(mut row, count)| {
            row["occurrences"] = count.into();
            row
        })
        .collect();
    Ok(())
}

pub fn scan(path: &Path) -> Result<Value> {
    let instance = Instance::load(path)?;
    let components = Components::locate()?;
    let cache = cache_location(&instance)?;
    let artifacts = components.artifacts()?;
    let fingerprint = instance.fingerprint(artifacts.iter().map(PathBuf::as_path))?;
    let cached = cache.join(format!("{fingerprint}.json"));
    if let Ok(file) = fs::File::open(&cached)
        && let Ok(value) = serde_json::from_reader::<_, Value>(file)
        && value["schema"] == "mcpreflight/v2"
        && value["input_sha256"] == fingerprint
    {
        return Ok(value);
    }
    let scratch = tempfile::tempdir_in(&cache)?;
    let mut report = Report {
        schema: "mcpreflight/v2", input_sha256: fingerprint, minecraft: instance.version.clone(),
        findings: Vec::new(), selected_providers: Value::Null, intermed_diagnostics: Value::Null, analysis: json!({}), reference_evidence: Vec::new(),
        coverage_gaps: vec![
            "Absolute checks cover symbolic class/member lookup, owner kind and static/instance shape; access control, verifier/dataflow, dynamic linkage and full reachability remain incomplete.".into(),
            "Arbitrary Mixin plugins, transformation chains, custom language adapters and dynamic loading are not executed.".into(),
            "Coverage is for the Prism Linux Fabric client. Dedicated-server selection and dynamic reachability are unverified.".into(),
        ],
    };
    report
        .coverage_gaps
        .extend(instance.platform_gaps.iter().cloned());
    let mut component_failed = false;
    match analyze_intermed(&instance, &components, scratch.path(), &cache) {
        Ok(value) => report.intermed_diagnostics = value,
        Err(error) => {
            component_failed = true;
            report.coverage_gaps.push(format!("InterMed: {error:#}"));
        }
    }
    if instance.loader_version != LOADER {
        report.coverage_gaps.push(format!(
            "pinned Fabric Loader {LOADER} does not match {}",
            instance.loader_version
        ));
    } else {
        match analyze_fabric(&instance, &components, scratch.path()) {
            Ok(snapshot) => {
                choices(&mut report, &snapshot);
                if snapshot["views"].is_array()
                    && let Err(error) = analyze_uika(
                        &instance,
                        &components,
                        &snapshot,
                        scratch.path(),
                        &mut report,
                    )
                {
                    component_failed = true;
                    report.coverage_gaps.push(format!("Uika: {error:#}"));
                }
            }
            Err(error) => {
                component_failed = true;
                report.coverage_gaps.push(format!("Fabric: {error:#}"));
            }
        }
    }
    report.coverage_gaps.sort();
    report.coverage_gaps.dedup();
    report
        .findings
        .sort_by(|a, b| (&a.code, &a.detail).cmp(&(&b.code, &b.detail)));
    let mut result = mcpreflight_reporting::json(&report)?;
    result["components"] =
        json!({"fabric_loader":LOADER,"intermed":INTERMED.trim(),"uika":UIKA.trim()});
    if !component_failed {
        let mut file = tempfile::NamedTempFile::new_in(&cache)?;
        serde_json::to_writer(&mut file, &result)?;
        file.flush()?;
        file.persist(cached)?;
    }
    Ok(result)
}
