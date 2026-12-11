use std::path::Path;

use serde_json::{Value, json};

#[must_use]
pub fn envelope(
    kind: &str,
    label: &str,
    seeds: &[u64],
    parameters: &Value,
    git_commit: &str,
    machine: &str,
) -> Value {
    json!({
        "kind": kind,
        "label": label,
        "seeds": seeds,
        "parameters": parameters,
        "git_commit": git_commit,
        "machine": machine,
    })
}

#[must_use]
pub fn current_git_commit() -> String {
    let output = std::process::Command::new("git")
        .args(["rev-parse", "HEAD"])
        .output();
    output
        .ok()
        .filter(|found| found.status.success())
        .map_or_else(
            || "unknown".to_owned(),
            |found| String::from_utf8_lossy(&found.stdout).trim().to_owned(),
        )
}

#[must_use]
pub fn machine_description() -> String {
    let cpus = std::thread::available_parallelism().map_or(0, std::num::NonZero::get);
    format!(
        "{} {}, {cpus} logical CPUs",
        std::env::consts::OS,
        std::env::consts::ARCH
    )
}

pub fn write(path: &Path, report: &Value) -> std::io::Result<()> {
    std::fs::write(path, serde_json::to_vec_pretty(report)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn envelope_carries_every_required_field() {
        let report = envelope(
            "faults",
            "measured",
            &[1, 2],
            &json!({ "customers": 3 }),
            "abc",
            "m",
        );
        assert_eq!(
            report,
            json!({
                "kind": "faults", "label": "measured", "seeds": [1, 2],
                "parameters": { "customers": 3 }, "git_commit": "abc", "machine": "m",
            })
        );
    }

    #[test]
    fn written_report_reads_back_identically() -> Result<(), Box<dyn std::error::Error>> {
        let path = std::env::temp_dir().join(format!("dq-report-{}.json", std::process::id()));
        let report = envelope("load", "measured", &[], &json!({}), "abc", "m");
        write(&path, &report)?;
        let read: Value = serde_json::from_slice(&std::fs::read(&path)?)?;
        std::fs::remove_file(&path)?;
        assert_eq!(read, report);
        Ok(())
    }

    #[test]
    fn machine_description_names_os_and_architecture() {
        let description = machine_description();
        assert!(description.contains(std::env::consts::OS));
        assert!(description.contains(std::env::consts::ARCH));
    }
}
