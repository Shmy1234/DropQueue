use std::collections::HashMap;
use std::ops::RangeInclusive;

use super::seeds::{SeedRangeError, parse_seed_range};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Options {
    pub plan_only: bool,
    values: HashMap<String, String>,
}

impl Options {
    pub fn seeds(&self) -> Result<RangeInclusive<u64>, ArgsError> {
        let value = self.values.get("seeds").ok_or(ArgsError::MissingSeeds)?;
        Ok(parse_seed_range(value)?)
    }

    pub fn number(&self, name: &str) -> Result<u32, ArgsError> {
        let value = self
            .values
            .get(name)
            .ok_or_else(|| ArgsError::Missing(name.to_owned()))?;
        value
            .parse()
            .map_err(|_| ArgsError::NotANumber(name.to_owned()))
    }

    #[must_use]
    pub fn text(&self, name: &str) -> Option<&str> {
        self.values.get(name).map(String::as_str)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArgsError {
    Usage,
    MissingValue(String),
    MissingSeeds,
    Missing(String),
    NotANumber(String),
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
            Self::Missing(name) => write!(formatter, "option --{name} is required"),
            Self::NotANumber(name) => write!(formatter, "option --{name} must be a whole number"),
            Self::Seeds(error) => error.fmt(formatter),
        }
    }
}

impl From<SeedRangeError> for ArgsError {
    fn from(error: SeedRangeError) -> Self {
        Self::Seeds(error)
    }
}

pub fn parse_options(arguments: &[String]) -> Result<Options, ArgsError> {
    let mut values = HashMap::new();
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
            values.insert(key.to_owned(), value.clone());
        }
    }
    Ok(Options { plan_only, values })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(line: &str) -> Vec<String> {
        line.split_whitespace().map(str::to_owned).collect()
    }

    #[test]
    fn parses_plan_only_with_a_seed_range() {
        let parsed = parse_options(&words("--seeds 7-9 --plan-only"));
        assert_eq!(parsed.clone().map(|options| options.plan_only), Ok(true));
        assert_eq!(parsed.and_then(|options| options.seeds()), Ok(7..=9));
    }

    #[test]
    fn reads_numbers_and_text_by_name() {
        let parsed = parse_options(&words("--customers 50 --report out.json"));
        assert_eq!(
            parsed
                .clone()
                .and_then(|options| options.number("customers")),
            Ok(50)
        );
        assert_eq!(
            parsed.map(|options| options.text("report").map(str::to_owned)),
            Ok(Some("out.json".to_owned()))
        );
    }

    #[test]
    fn rejects_missing_values_stray_words_and_bad_numbers() {
        assert_eq!(
            parse_options(&words("--seeds")),
            Err(ArgsError::MissingValue("--seeds".to_owned()))
        );
        assert_eq!(parse_options(&words("seeds 1-2")), Err(ArgsError::Usage));
        let options = parse_options(&words("--units many"));
        assert_eq!(
            options.and_then(|found| found.number("units")),
            Err(ArgsError::NotANumber("units".to_owned()))
        );
        let empty = parse_options(&[]);
        assert_eq!(
            empty.and_then(|found| found.seeds()),
            Err(ArgsError::MissingSeeds)
        );
    }
}
