use anyhow::{Context, Result, bail};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::env;
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};

pub struct Instance {
    pub prism_root: PathBuf,
    pub root: PathBuf,
    pub mods: PathBuf,
    pub config: PathBuf,
    pub minecraft: PathBuf,
    pub version: String,
    pub loader_version: String,
    pub java: PathBuf,
    pub libraries: BTreeSet<PathBuf>,
    pub assets: PathBuf,
    pub asset_index: Option<String>,
    pub platform_gaps: Vec<String>,
    pub crash_reports: Vec<PathBuf>,
    inputs: BTreeSet<PathBuf>,
}

fn json(path: &Path) -> Result<Value> {
    Ok(serde_json::from_slice(
        &fs::read(path).with_context(|| format!("reading {}", path.display()))?,
    )?)
}

fn files(path: &Path) -> Result<Vec<PathBuf>> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    let mut files = Vec::new();
    for entry in fs::read_dir(path)? {
        let entry = entry?;
        if entry.path().is_file() {
            files.push(entry.path());
        }
    }
    files.sort();
    Ok(files)
}

fn library(base: &Path, coordinates: &str) -> Option<PathBuf> {
    let parts: Vec<_> = coordinates.split(':').collect();
    let [group, artifact, version, classifier @ ..] = parts.as_slice() else {
        return None;
    };
    let classifier = classifier
        .first()
        .map_or(String::new(), |s| format!("-{s}"));
    Some(
        base.join(group.replace('.', "/"))
            .join(artifact)
            .join(version)
            .join(format!("{artifact}-{version}{classifier}.jar")),
    )
}

impl Instance {
    pub fn load(path: &Path) -> Result<Self> {
        let path = path.canonicalize()?;
        let (root, prism_root) = if path.join("mmc-pack.json").is_file() {
            let root = if path.join("minecraft/mods").is_dir() {
                path.join("minecraft")
            } else {
                path.join(".minecraft")
            };
            (root, path)
        } else {
            (
                path.clone(),
                path.parent()
                    .context("expected Prism instance directory")?
                    .to_owned(),
            )
        };
        let home = env::var_os("HOME").context("HOME is not set")?;
        let prism = env::var_os("MCPREFLIGHT_PRISM_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(home).join(".local/share/PrismLauncher"));
        let pack = prism_root.join("mmc-pack.json");
        let launcher = prism_root.join("instance.cfg");
        let components = json(&pack)?;
        let components = components["components"]
            .as_array()
            .context("missing Prism components")?;
        let mut inputs = BTreeSet::from([pack]);
        let mut libraries = BTreeSet::new();
        let mut platform_gaps = Vec::new();
        let mut minecraft = None;
        let mut version = None;
        let mut loader_version = None;
        let mut asset_index = None;
        for component in components {
            let uid = component["uid"].as_str().context("missing component ID")?;
            let release = component["version"]
                .as_str()
                .context("missing component version")?;
            if uid == "net.fabricmc.fabric-loader" {
                loader_version = Some(release.to_owned());
            }
            if uid == "net.minecraft" {
                version = Some(release.to_owned());
            }
            let path = prism.join("meta").join(uid).join(format!("{release}.json"));
            if !path.is_file() {
                platform_gaps.push(format!(
                    "Prism component metadata unavailable: {uid} {release}"
                ));
                continue;
            }
            inputs.insert(path.clone());
            let metadata = json(&path)?;
            if uid == "net.minecraft" {
                asset_index = metadata["assetIndex"]["id"].as_str().map(str::to_owned);
            }
            let candidates = metadata["libraries"]
                .as_array()
                .into_iter()
                .flatten()
                .chain(metadata.get("mainJar"));
            for item in candidates {
                if let Some(rules) = item["rules"].as_array() {
                    let mut allow = false;
                    for rule in rules {
                        if rule["os"]["name"].as_str().is_some_and(|n| n != "linux") {
                            continue;
                        }
                        if rule.get("features").is_some()
                            || rule["os"].get("arch").is_some()
                            || rule["os"].get("version").is_some()
                        {
                            platform_gaps.push(format!(
                                "conditional library rule not resolved: {}",
                                item["name"]
                            ));
                            continue;
                        }
                        allow = rule["action"] == "allow";
                    }
                    if !allow {
                        continue;
                    }
                }
                let Some(name) = item["name"].as_str() else {
                    continue;
                };
                let Some(path) = library(&prism.join("libraries"), name) else {
                    continue;
                };
                if !path.is_file() {
                    platform_gaps.push(format!("runtime library unavailable: {name}"));
                    continue;
                }
                inputs.insert(path.clone());
                if metadata["mainJar"]["name"] == name && uid == "net.minecraft" {
                    minecraft = Some(path);
                } else {
                    libraries.insert(path);
                }
            }
        }
        let config = root.join("config");
        let mods = root.join("mods");
        if !mods.is_dir() {
            bail!("missing mods directory: {}", mods.display());
        }
        inputs.extend(files(&mods)?);
        inputs.extend(files(&config)?);
        inputs.extend(files(&root.join("logs"))?);
        let crash_reports = files(&root.join("crash-reports"))?;
        inputs.extend(crash_reports.iter().cloned());
        let mut java = env::var_os("PATH")
            .into_iter()
            .flat_map(|value| env::split_paths(&value).collect::<Vec<_>>())
            .map(|directory| directory.join("java"))
            .find(|path| path.is_file())
            .context("Java executable is not on PATH")?
            .canonicalize()?;
        if launcher.is_file() {
            inputs.insert(launcher.clone());
            let contents = fs::read_to_string(launcher)?;
            if contents
                .lines()
                .any(|line| line == "OverrideJavaLocation=true")
            {
                match contents
                    .lines()
                    .find_map(|line| line.strip_prefix("JavaPath="))
                    .map(PathBuf::from)
                {
                    Some(path) if path.is_absolute() => match path.canonicalize() {
                        Ok(path)
                            if !path.starts_with(&prism_root)
                                && path.file_name().is_some_and(|name| name == "java")
                                && path.parent().and_then(Path::parent).is_some_and(|jdk| {
                                    jdk.join("lib/modules").is_file()
                                        && jdk.join("release").is_file()
                                }) =>
                        {
                            java = path
                        }
                        _ => platform_gaps
                            .push("configured Java is not a host JDK outside the instance".into()),
                    },
                    _ => platform_gaps.push("configured Java executable unavailable".into()),
                }
            }
        }
        if java.starts_with(&prism_root) || java.starts_with(&root) {
            bail!("Java executable may not reside in the instance");
        }
        if java.is_file() {
            inputs.insert(java.clone());
        }
        if let Some(image) = java
            .parent()
            .and_then(Path::parent)
            .map(|home| home.join("lib/modules"))
            && image.is_file()
        {
            inputs.insert(image);
        }
        Ok(Self {
            root,
            prism_root,
            config,
            mods,
            java,
            libraries,
            assets: prism.join("assets"),
            asset_index,
            platform_gaps,
            crash_reports,
            inputs,
            minecraft: minecraft.context("Minecraft runtime JAR unavailable")?,
            version: version.context("Minecraft component unavailable")?,
            loader_version: loader_version.context("Fabric component unavailable")?,
        })
    }

    pub fn fingerprint<'a>(&'a self, tools: impl IntoIterator<Item = &'a Path>) -> Result<String> {
        let mut hash = Sha256::new();
        hash.update(b"mcpreflight/v1\0");
        hash.update(self.root.as_os_str().as_encoded_bytes());
        for file in self.inputs.iter().map(PathBuf::as_path).chain(tools) {
            let mut content = Sha256::new();
            io::copy(
                &mut File::open(file).with_context(|| format!("hashing {}", file.display()))?,
                &mut content,
            )?;
            let name = file.as_os_str().as_encoded_bytes();
            hash.update((name.len() as u64).to_le_bytes());
            hash.update(name);
            hash.update(content.finalize());
        }
        Ok(format!("{:x}", hash.finalize()))
    }
}
