use std::ops::RangeInclusive;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeedRangeError;

impl std::fmt::Display for SeedRangeError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("seeds must look like A-B with A <= B, or a single number")
    }
}

pub fn parse_seed_range(value: &str) -> Result<RangeInclusive<u64>, SeedRangeError> {
    let (first, last) = value.split_once('-').unwrap_or((value, value));
    let first: u64 = first.parse().map_err(|_| SeedRangeError)?;
    let last: u64 = last.parse().map_err(|_| SeedRangeError)?;
    if first <= last {
        Ok(first..=last)
    } else {
        Err(SeedRangeError)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_ranges_and_single_numbers() {
        assert_eq!(parse_seed_range("7-9"), Ok(7..=9));
        assert_eq!(parse_seed_range("7-7"), Ok(7..=7));
        assert_eq!(parse_seed_range("12"), Ok(12..=12));
    }

    #[test]
    fn rejects_reversed_empty_and_non_numeric() {
        for bad in ["9-7", "", "a-b", "1-", "-3", "1-2-3"] {
            assert_eq!(parse_seed_range(bad), Err(SeedRangeError), "{bad}");
        }
    }
}
