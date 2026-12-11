use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

#[must_use]
pub fn parse_rfc3339(value: &str) -> Option<OffsetDateTime> {
    OffsetDateTime::parse(value, &Rfc3339).ok()
}

#[must_use]
pub fn format_rfc3339(instant: OffsetDateTime) -> String {
    instant.format(&Rfc3339).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::datetime;

    #[test]
    fn parses_and_formats_utc_instants() {
        let instant = parse_rfc3339("2030-01-01T00:00:50Z");
        assert_eq!(instant, Some(datetime!(2030-01-01 0:00:50 UTC)));
        assert_eq!(
            format_rfc3339(datetime!(2030-01-01 0:00:50 UTC)),
            "2030-01-01T00:00:50Z"
        );
    }

    #[test]
    fn rejects_text_that_is_not_rfc3339() {
        assert_eq!(parse_rfc3339("yesterday"), None);
        assert_eq!(parse_rfc3339("2030-01-01"), None);
        assert_eq!(parse_rfc3339(""), None);
    }

    #[test]
    fn parses_non_utc_offsets_and_round_trips_formatting() {
        let with_offset = parse_rfc3339("2030-01-01T02:00:50+02:00");
        assert_eq!(with_offset, Some(datetime!(2030-01-01 0:00:50 UTC)));
        let formatted = with_offset.map(format_rfc3339);
        assert_eq!(formatted.as_deref(), Some("2030-01-01T02:00:50+02:00"));
        assert_eq!(
            formatted.as_deref().and_then(parse_rfc3339),
            Some(datetime!(2030-01-01 0:00:50 UTC))
        );
    }
}
