use std::process::Output;

use serde_json::Value;

use super::{Res, admin_database_url, number, run_harness, service_binary};

pub const VIOLATION_KINDS: [&str; 4] = [
    "oversell",
    "double_confirmation",
    "idempotency_mismatch",
    "lost_confirmation",
];

pub fn report_path(name: &str) -> String {
    let file = format!("dropqueue-acceptance-{}-{name}.json", std::process::id());
    std::env::temp_dir()
        .join(file)
        .to_string_lossy()
        .into_owned()
}

pub async fn run_report(subcommand: &str, options: &[&str], with_service: bool) -> Res<Value> {
    let path = report_path(subcommand);
    let mut arguments: Vec<String> = vec![subcommand.to_owned()];
    arguments.extend(options.iter().map(|option| (*option).to_owned()));
    if with_service {
        arguments.extend(["--service-bin".to_owned(), service_binary().to_owned()]);
        arguments.extend(["--database-url".to_owned(), admin_database_url()?]);
    }
    arguments.extend(["--report".to_owned(), path.clone()]);
    let output = run_harness(&arguments).await?;
    succeeded(&output)?;
    Ok(serde_json::from_str(&std::fs::read_to_string(&path)?)?)
}

pub fn succeeded(output: &Output) -> Res<()> {
    if output.status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr);
        Err(format!("harness failed with {}: {stderr}", output.status).into())
    }
}

pub fn assert_zero_violations(report: &Value) -> Res<()> {
    for kind in VIOLATION_KINDS {
        assert_eq!(number(&report["violations"], kind)?, 0, "{kind} violations");
    }
    Ok(())
}

pub fn share(report: &Value, policy: &str, group: &str) -> Res<f64> {
    report["win_share"][policy][group]
        .as_f64()
        .ok_or_else(|| format!("missing win share {policy}/{group}").into())
}
