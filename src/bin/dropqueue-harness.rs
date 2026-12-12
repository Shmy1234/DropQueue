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
        "load" => load(&options),
        "demo" => demo(&options),
        other => Err(format!("command {other} is not available yet")),
    }
}

fn runtime() -> Result<tokio::runtime::Runtime, String> {
    tokio::runtime::Runtime::new().map_err(|error| error.to_string())
}

fn required<'a>(options: &'a Options, name: &str) -> Result<&'a str, String> {
    options
        .text(name)
        .ok_or_else(|| format!("option --{name} is required"))
}

fn faults(options: &Options) -> Result<(), String> {
    let seeds: Vec<u64> = options
        .seeds()
        .map_err(|error| error.to_string())?
        .collect();
    if options.plan_only {
        for seed in seeds {
            println!("{}", plan_line(seed));
        }
        return Ok(());
    }
    let binary = required(options, "service-bin")?;
    let database_url = required(options, "database-url")?;
    let path = required(options, "report")?;
    let results = runtime()?.block_on(async {
        let mut results = Vec::new();
        for seed in &seeds {
            let plan = harness::plan::generate(*seed);
            results.push(harness::faults::run_seed(*seed, &plan, binary, database_url).await?);
            eprintln!("seed {seed} done");
        }
        Ok::<_, String>(results)
    })?;
    let mut report = envelope(
        "faults",
        "measured",
        &seeds,
        &serde_json::json!({ "seeds": seeds.len() }),
        &current_git_commit(),
        &machine_description(),
    );
    harness::faults::fill_report(&mut report, &results);
    write(Path::new(path), &report).map_err(|error| error.to_string())
}

fn load(options: &Options) -> Result<(), String> {
    let failed = |error: ArgsError| error.to_string();
    let customers = options.number("customers").map_err(failed)?;
    let units = options.number("units").map_err(failed)?;
    let concurrency = options.number("concurrency").map_err(failed)?;
    if customers == 0 || units == 0 || concurrency == 0 {
        return Err("customers, units and concurrency must be positive".to_owned());
    }
    let binary = required(options, "service-bin")?;
    let database_url = required(options, "database-url")?;
    let path = required(options, "report")?;
    let result = runtime()?.block_on(harness::load::run(
        customers,
        units,
        concurrency,
        binary,
        database_url,
    ))?;
    let mut report = envelope(
        "load",
        "measured",
        &[],
        &serde_json::json!({ "customers": customers, "units": units, "concurrency": concurrency }),
        &current_git_commit(),
        &machine_description(),
    );
    if let (Some(target), Value::Object(body)) = (
        report.as_object_mut(),
        harness::load::report_body(&result, customers, units, concurrency),
    ) {
        target.extend(body);
    }
    write(Path::new(path), &report).map_err(|error| error.to_string())?;
    result.validate(customers, units)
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

fn demo(options: &Options) -> Result<(), String> {
    let failed = |error: ArgsError| error.to_string();
    let seed = u64::from(options.number("seed").map_err(failed)?);
    let customers = options.number("customers").map_err(failed)?;
    let units = options.number("units").map_err(failed)?;
    let secret = |name: &str| std::env::var(name).map_err(|_| format!("{name} must be set"));
    let target = harness::demo::Target {
        base: required(options, "service-url")?.to_owned(),
        operator_key: secret("OPERATOR_API_KEY")?,
        webhook_secret: secret("PAYMENT_WEBHOOK_SECRET")?,
    };
    let summary = runtime()?.block_on(harness::demo::run(&target, seed, customers, units))?;
    println!("{summary}");
    Ok(())
}
