use std::collections::HashMap;
use std::ops::RangeInclusive;

use super::seeds::{SeedRangeError, parse_seed_range};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FaultsArgs {
    pub seeds: RangeInclusive<u64>,
    pub plan_only: bool,
    pub options: HashMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArgsError {
    Usage,
    MissingValue(String),
    MissingSeeds,
    Seeds(SeedRangeError),
}

impl std::fmt::Display for ArgsError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Usage => {
                formatter.write_str("usage: dropqueue-harness faults|load|fairness [options]")
            }
            Self::MissingValue(name) => write!(formatter, "option {name} needs a value"),
            Self::MissingSeeds => formatter.write_str("option --seeds is required"),
            Self::Seeds(error) => error.fmt(formatter),
        }
    }
}

impl From<SeedRangeError> for ArgsError {
    fn from(error: SeedRangeError) -> Self {
        Self::Seeds(error)
    }
}

pub fn parse_faults(arguments: &[String]) -> Result<FaultsArgs, ArgsError> {
    let mut options = HashMap::new();
    let mut plan_only = false;
    let mut remaining = arguments.iter();
    while let Some(name) = remaining.next() {
        let key = name.strip_prefix("--").ok_or(ArgsError::Usage)?;
        if key == "plan-only" {
            plan_only = true;
        } else {
            let value = remaining
                .next()
                .ok_or_else(|| ArgsError::MissingValue(name.clone()))?;
            options.insert(key.to_owned(), value.clone());
        }
    }
    let seeds = parse_seed_range(options.get("seeds").ok_or(ArgsError::MissingSeeds)?)?;
    Ok(FaultsArgs {
        seeds,
        plan_only,
        options,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(line: &str) -> Vec<String> {
        line.split_whitespace().map(str::to_owned).collect()
    }

    #[test]
    fn parses_plan_only_with_a_seed_range() {
        let parsed = parse_faults(&words("--seeds 7-9 --plan-only"));
        assert_eq!(
            parsed.map(|args| (args.seeds, args.plan_only)),
            Ok((7..=9, true))
        );
    }

    #[test]
    fn keeps_other_options_by_name() {
        let parsed = parse_faults(&words("--seeds 1-2 --report out.json"));
        let report = parsed.map(|args| args.options.get("report").cloned());
        assert_eq!(report, Ok(Some("out.json".to_owned())));
    }

    #[test]
    fn rejects_missing_seeds_missing_values_and_stray_words() {
        assert_eq!(
            parse_faults(&words("--plan-only")),
            Err(ArgsError::MissingSeeds)
        );
        assert_eq!(
            parse_faults(&words("--seeds")),
            Err(ArgsError::MissingValue("--seeds".to_owned()))
        );
        assert_eq!(parse_faults(&words("seeds 1-2")), Err(ArgsError::Usage));
    }
}
