use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
};

pub struct FixtureInput<'a> {
    pub path: &'a Path,
    pub sha256: &'a str,
}

pub const FILE_NAME: &str = "mcpreflight-runtime-fixture.jar";
const CASES: &[&str] = &[
    "aerialhell.graveyard.entity_registration",
    "aerialhell.shadow_troll.day_night_shade",
    "graveyard.hostile_entity.day_night_shade",
    "aerialhell.graveyard.mixin_bridge",
    "reliable_gliders.conventional_crafting",
    "reliable_gliders.gliding",
    "reliable_gliders.emi_reload",
    "reliable_gliders.emi_anvil",
    "graveyard.pfm.smoldering_wood_light",
    "world.save_and_reload",
];

pub fn copy(input: FixtureInput<'_>, production: &Path, run: &Path) -> Result<PathBuf> {
    ensure!(
        input.sha256.len() == 64
            && input
                .sha256
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)),
        "fixture requires the reviewed lowercase SHA-256"
    );
    let source = input.path.canonicalize()?;
    ensure!(
        !source.starts_with(production.canonicalize()?)
            && source.is_file()
            && source
                .extension()
                .is_some_and(|extension| extension == "jar"),
        "fixture must be a separate reviewed JAR outside production"
    );
    ensure!(
        super::hash(&source)? == input.sha256,
        "fixture source hash does not match approval"
    );
    let target = run.join("fixture.jar");
    fs::copy(source, &target)?;
    ensure!(
        super::hash(&target)? == input.sha256,
        "fixture changed during staging"
    );
    Ok(target)
}

pub fn observe(work: &Path, fixture: Option<&Path>) -> Result<Value> {
    let Some(fixture) = fixture else {
        return Ok(
            json!({"state":"NOT_VALIDATED","reason":"no reviewed synthetic world fixture was explicitly supplied",
            "available_case_contracts":CASES}),
        );
    };
    let sha256 = super::hash(fixture)?;
    let Some(path) = super::validated_guest_path(work, "game/mcpreflight-fixture-result.json")
    else {
        return Ok(json!({"state":"NO_FIXTURE_RESULT","fixture_sha256":sha256}));
    };
    ensure!(
        fs::metadata(&path)?.len() <= 65536,
        "fixture result exceeds 64 KiB"
    );
    let document = super::read_data(&path)?;
    let results = document["cases"]
        .as_array()
        .context("missing fixture cases")?;
    let mut observed = std::collections::BTreeMap::new();
    ensure!(
        document["schema"] == "mcpreflight-synthetic-fixture/v1",
        "unknown fixture schema"
    );
    for result in results {
        let id = result["id"].as_str().context("invalid fixture case ID")?;
        let status = result["status"]
            .as_str()
            .context("invalid fixture case status")?;
        ensure!(
            CASES.contains(&id) && ["PASS", "FAIL", "SKIP"].contains(&status),
            "unrecognized fixture case/result: {id}"
        );
        ensure!(
            observed.insert(id, status).is_none(),
            "duplicate synthetic fixture result: {id}"
        );
    }
    Ok(
        json!({"state":"FIXTURE_SELF_REPORT_OBSERVED","fixture_sha256":sha256,"cases":observed,
        "missing_cases":CASES.iter().filter(|id|!observed.contains_key(**id)).collect::<Vec<_>>(),
        "attestation":"guest observations are untrusted and never grant release qualification"}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn synthetic_results_remain_self_reported() -> Result<()> {
        let dir = tempfile::tempdir_in("/tmp")?;
        let root = dir.path();
        let fixture = root.join("fixture.jar");
        fs::write(&fixture, b"synthetic")?;
        fs::create_dir(root.join("game"))?;
        let path = root.join("game/mcpreflight-fixture-result.json");
        let record = json!({"id":"reliable_gliders.gliding","status":"PASS"});
        fs::write(
            &path,
            serde_json::to_vec(
                &json!({"schema":"mcpreflight-synthetic-fixture/v1","cases":[record]}),
            )?,
        )?;
        let observed = observe(root, Some(&fixture))?;
        assert_eq!(observed["state"], "FIXTURE_SELF_REPORT_OBSERVED");
        assert_eq!(observed["cases"]["reliable_gliders.gliding"], "PASS");
        assert_eq!(
            observed["missing_cases"].as_array().map(Vec::len),
            Some(CASES.len() - 1)
        );
        fs::write(
            &path,
            serde_json::to_vec(
                &json!({"schema":"mcpreflight-synthetic-fixture/v1","cases":[record,record]}),
            )?,
        )?;
        assert!(observe(root, Some(&fixture)).is_err());
        Ok(())
    }
}
