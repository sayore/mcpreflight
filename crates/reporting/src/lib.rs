use mcpreflight_contracts::Report;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, Write};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Detail {
    Summary,
    Standard,
    Full,
}

fn array(value: &Value) -> impl Iterator<Item = &Value> {
    value.as_array().into_iter().flatten()
}

fn high_signal(row: &Value) -> bool {
    row["id"].as_str().is_some_and(|id| {
        id.starts_with("mixin-conflict-pair:")
            || (id.starts_with("mixin-apply:") && !id.contains("refmap_"))
            || (row["category"] == "dependency" && row["severity"] == "error")
    })
}

fn counts(groups: &Value) -> Value {
    let mut counts = BTreeMap::<_, u64>::new();
    for row in array(groups) {
        let key = (
            row["mode"].as_str().unwrap_or(""),
            row["cause"].as_str().unwrap_or(""),
            row["classification"].as_str().unwrap_or(""),
        );
        *counts.entry(key).or_default() += row["occurrences"].as_u64().unwrap_or(0);
    }
    counts.into_iter().map(|((mode, cause, classification), count)|
        json!({"mode":mode,"cause":cause,"classification":classification,"occurrences":count})).collect()
}

pub fn coverage(value: &Value, grouped: bool) -> Value {
    let mut analysis = value["analysis"].clone();
    let groups = analysis
        .as_object_mut()
        .and_then(|a| a.remove("reference_groups"))
        .unwrap_or(Value::Null);
    let mut result = json!({"gaps":value["coverage_gaps"],"analysis":analysis,"reference_counts":counts(&groups)});
    if grouped {
        result["reference_groups"] = groups;
    }
    result
}

struct Table {
    ids: BTreeMap<String, usize>,
    values: Vec<Value>,
}

impl Table {
    fn new<'a>(values: impl Iterator<Item = &'a Value>) -> Self {
        let unique: BTreeSet<_> = values
            .filter(|value| !value.is_null())
            .map(Value::to_string)
            .collect();
        let values = unique
            .iter()
            .map(|value| serde_json::from_str(value).expect("serialized JSON"))
            .collect();
        let ids = unique
            .into_iter()
            .enumerate()
            .map(|(id, value)| (value, id))
            .collect();
        Self { ids, values }
    }

    fn replace(&self, row: &mut Value, field: &str, normalized: &str) {
        if let Some(value) = row.as_object_mut().and_then(|row| row.remove(field))
            && let Some(id) = self.ids.get(&value.to_string())
        {
            row[normalized] = (*id as u64).into();
        }
    }
}

pub fn project(value: &Value, detail: Detail) -> Value {
    let findings: Vec<_> = array(&value["findings"])
        .filter(|f| detail != Detail::Summary || f["start_blocker"] == true)
        .collect();
    let observations = &value["intermed_diagnostics"];
    let high: Vec<_> = array(observations).filter(|row| high_signal(row)).collect();
    let mut result = json!({
        "schema":"mcpreflight/v2", "input_sha256":value["input_sha256"], "exit_code":value["exit_code"],
        "minecraft":value["minecraft"], "components":value["components"], "findings":findings,
        "coverage":coverage(value, detail == Detail::Full),
        "counts":{"findings":array(&value["findings"]).count(),"selected_providers":array(&value["selected_providers"]).count(),
                  "intermed_total":array(observations).count(),"intermed_standard":high.len()},
    });
    if detail == Detail::Summary {
        return result;
    }
    result["providers"] = value["selected_providers"].clone();
    // Legacy key omitted in v2. Provider identities are emitted once.
    if detail == Detail::Standard {
        result["observations"] = json!(high.iter().map(|row| {
            json!({"id":row["id"],"title":row["title"],"status":row["status"],"category":row["category"]})
        }).collect::<Vec<_>>());
        return result;
    }
    let raw = &value["reference_evidence"];
    let artifacts = Table::new(
        array(raw)
            .flat_map(|r| [&r["source"], &r["provider"]])
            .chain(array(&result["coverage"]["reference_groups"]).map(|r| &r["provider"])),
    );
    let evidence = Table::new(array(observations).map(|row| &row["evidence"]));
    let mut references: Vec<_> = array(raw).cloned().collect();
    let mut symbols = Vec::new();
    for row in &mut references {
        artifacts.replace(row, "source", "source_id");
        artifacts.replace(row, "provider", "provider_id");
        let fields = row.as_object_mut().expect("reference record");
        let mut symbol = serde_json::Map::new();
        for key in ["owner", "kind", "member", "descriptor", "expected_static"] {
            if let Some(value) = fields.remove(key) {
                symbol.insert(key.into(), value);
            }
        }
        let symbol = Value::Object(symbol);
        symbols.push(symbol.clone());
        row["symbol"] = symbol;
    }
    let symbols = Table::new(symbols.iter());
    for row in &mut references {
        symbols.replace(row, "symbol", "symbol_id");
    }
    if let Some(groups) = result["coverage"]["reference_groups"].as_array_mut() {
        for group in groups {
            artifacts.replace(group, "provider", "provider_id");
        }
    }
    let mut intermed: Vec<_> = array(observations).cloned().collect();
    for row in &mut intermed {
        evidence.replace(row, "evidence", "evidence_id");
    }
    result["raw"] = json!({"linkage_artifacts":artifacts.values,"linkage_symbols":symbols.values,"linkage_references":references,
        "intermed_evidence":evidence.values,"intermed_observations":intermed});
    result
}

pub fn jsonl(mut out: impl Write, document: &Value) -> io::Result<()> {
    fn line(mut out: impl Write, r#type: &str, data: &Value) -> io::Result<()> {
        serde_json::to_writer(&mut out, &json!({"type":r#type,"data":data}))?;
        out.write_all(b"\n")
    }
    let mut header = document.clone();
    for key in ["findings", "providers", "observations", "coverage", "raw"] {
        if let Some(object) = header.as_object_mut() {
            object.remove(key);
        }
    }
    line(&mut out, "report", &header)?;
    for key in ["findings", "providers", "observations"] {
        for row in array(&document[key]) {
            line(&mut out, key, row)?;
        }
    }
    if let Some(coverage) = document.get("coverage") {
        let mut overview = coverage.clone();
        if let Some(object) = overview.as_object_mut() {
            object.remove("reference_groups");
        }
        line(&mut out, "coverage", &overview)?;
        for row in array(&coverage["reference_groups"]) {
            line(&mut out, "reference_group", row)?;
        }
    }
    if let Some(tables) = document["raw"].as_object() {
        for (name, rows) in tables {
            for (id, row) in array(rows).enumerate() {
                line(&mut out, name, &json!({"id":id,"row":row}))?;
            }
        }
    }
    Ok(())
}

pub fn terminal(value: &Value) {
    println!(
        "mcpreflight · Minecraft {}",
        value["minecraft"].as_str().unwrap_or("?")
    );
    if let Some(findings) = value["findings"].as_array() {
        for finding in findings {
            println!(
                "[{}] {} — {}",
                finding["status"].as_str().unwrap_or("?"),
                finding["code"].as_str().unwrap_or("?"),
                finding["detail"].as_str().unwrap_or("?")
            );
            if let Some(cause) = finding["evidence"].get("causality") {
                println!(
                    "  Cause {} → {} · {}",
                    cause["causing_mods"], cause["affected_mod"], cause["jvm_error"]
                );
                println!(
                    "  JVM access flags {} → {}",
                    cause["access_flags"]["original_access"],
                    cause["access_flags"]["effective_access"]
                );
            }
        }
        println!("{} findings", findings.len());
    }
    if let Some(gaps) = value["coverage"]["gaps"].as_array() {
        for gap in gaps {
            println!("Coverage — {}", gap.as_str().unwrap_or("?"));
        }
    }
    for row in array(&value["observations"]) {
        println!(
            "[{}] {}",
            row["status"].as_str().unwrap_or("?"),
            row["title"].as_str().unwrap_or("?")
        );
    }
    for row in array(&value["coverage"]["reference_counts"]) {
        println!(
            "{} · {} · {}",
            row["mode"].as_str().unwrap_or("?"),
            row["cause"].as_str().unwrap_or("?"),
            row["occurrences"]
        );
    }
    if let Some(tables) = value["raw"].as_object() {
        for (name, rows) in tables {
            println!("\n{name}");
            for (index, row) in array(rows).enumerate() {
                println!("{index} {row}");
            }
        }
    }
}

pub fn json(report: &Report) -> serde_json::Result<Value> {
    let mut value = serde_json::to_value(report)?;
    value["exit_code"] = report.status().into();
    Ok(value)
}
