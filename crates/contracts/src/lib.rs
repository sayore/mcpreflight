use serde::Serialize;
use serde_json::Value;

#[derive(Debug, Serialize)]
pub struct Finding {
    pub code: String,
    pub status: &'static str,
    pub start_blocker: bool,
    pub detail: String,
    pub evidence: Value,
}

#[derive(Debug, Serialize)]
pub struct Report {
    pub schema: &'static str,
    pub input_sha256: String,
    pub minecraft: String,
    pub coverage_gaps: Vec<String>,
    pub findings: Vec<Finding>,
    pub selected_providers: Value,
    pub intermed_diagnostics: Value,
    pub analysis: Value,
    pub reference_evidence: Vec<Value>,
}

impl Report {
    pub fn status(&self) -> i32 {
        if self.findings.iter().any(|finding| finding.start_blocker) {
            1
        } else if !self.coverage_gaps.is_empty() {
            2
        } else {
            0
        }
    }
}
