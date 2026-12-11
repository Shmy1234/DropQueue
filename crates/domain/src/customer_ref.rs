use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CustomerRef(String);

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CustomerRefError {
    #[error("customer reference must be 1 to 64 characters")]
    Length,
    #[error("customer reference may only use A-Z a-z 0-9 . _ -")]
    Character,
}

impl CustomerRef {
    pub fn parse(value: &str) -> Result<Self, CustomerRefError> {
        let length = value.chars().count();
        if !(1..=64).contains(&length) {
            return Err(CustomerRefError::Length);
        }
        if !value.chars().all(is_allowed) {
            return Err(CustomerRefError::Character);
        }
        Ok(Self(value.to_owned()))
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

fn is_allowed(character: char) -> bool {
    character.is_ascii_alphanumeric() || matches!(character, '.' | '_' | '-')
}

impl fmt::Display for CustomerRef {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_the_documented_alphabet_and_bounds() {
        assert!(CustomerRef::parse("a").is_ok());
        assert!(CustomerRef::parse(&"Z".repeat(64)).is_ok());
        assert!(CustomerRef::parse("a.b_c-9").is_ok());
    }

    #[test]
    fn rejects_empty_overlong_and_foreign_characters() {
        assert_eq!(CustomerRef::parse(""), Err(CustomerRefError::Length));
        assert_eq!(
            CustomerRef::parse(&"a".repeat(65)),
            Err(CustomerRefError::Length)
        );
        assert_eq!(CustomerRef::parse("a b"), Err(CustomerRefError::Character));
        assert_eq!(
            CustomerRef::parse("caf\u{e9}"),
            Err(CustomerRefError::Character)
        );
    }
}
