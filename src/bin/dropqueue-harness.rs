#[path = "../harness/mod.rs"]
mod harness;

use std::path::Path;
use std::process::ExitCode;

use harness::args::{ArgsError, Options, parse_options};
use harness::fairness::{Outcome, population_json, report_parameters, simulate, win_share_json};
use harness::plan::plan_line;
use harness::report::{current_git_commit, envelope, machine_description, write};
use serde_json::Value;

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    match run(&arguments) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("dropqueue-harness: {message}");
            ExitCode::FAILURE
        }
    }
}

fn run(arguments: &[String]) -> Result<(), String> {
    let (command, rest) = arguments
        .split_first()
        .ok_or_else(|| ArgsError::Usage.to_string())?;
    let options = parse_options(rest).map_err(|error| error.to_string())?;
    match command.as_str() {
        "faults" => faults(&options),
        "fairness" => fairness(&options),
        other => Err(format!("command {other} is not available yet")),
    }
}

fn faults(options: &Options) -> Result<(), String> {
    if !options.plan_only {
        return Err("fault runs are not available yet; use --plan-only".to_owned());
    }
    for seed in options.seeds().map_err(|error| error.to_string())? {
        println!("{}", plan_line(seed));
    }
    Ok(())
}

fn fairness(options: &Options) -> Result<(), String> {
    let failed = |error: ArgsError| error.to_string();
    let seeds: Vec<u64> = options.seeds().map_err(failed)?.collect();
    let customers = options.number("customers").map_err(failed)?;
    let units = options.number("units").map_err(failed)?;
    let path = options
        .text("report")
        .ok_or("option --report is required")?;
    let outcomes: Vec<Outcome> = seeds
        .iter()
        .map(|seed| simulate(*seed, customers, units))
        .collect();
    let mut report = envelope(
        "fairness",
        "simulated",
        &seeds,
        &report_parameters(customers, units),
        &current_git_commit(),
        &machine_description(),
    );
    add_shares(&mut report, customers, &outcomes);
    write(Path::new(path), &report).map_err(|error| error.to_string())
}

fn add_shares(report: &mut Value, customers: u32, outcomes: &[Outcome]) {
    report["customers"] = customers.into();
    report["units"] = report["parameters"]["units"].clone();
    report["population_share"] = population_json(customers);
    report["win_share"] = win_share_json(outcomes);
}
