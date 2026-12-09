#[path = "../harness/mod.rs"]
mod harness;

use std::process::ExitCode;

use harness::args::{ArgsError, parse_faults};
use harness::plan::plan_line;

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
    match arguments.split_first() {
        Some((command, rest)) if command == "faults" => faults(rest),
        Some((command, _)) => Err(format!("command {command} is not available yet")),
        None => Err(ArgsError::Usage.to_string()),
    }
}

fn faults(arguments: &[String]) -> Result<(), String> {
    let parsed = parse_faults(arguments).map_err(|error| error.to_string())?;
    if !parsed.plan_only {
        return Err("fault runs are not available yet; use --plan-only".to_owned());
    }
    for seed in parsed.seeds {
        println!("{}", plan_line(seed));
    }
    Ok(())
}
