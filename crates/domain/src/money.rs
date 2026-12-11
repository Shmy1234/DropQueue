#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Currency(String);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Quantity(u8);

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum MoneyError {
    #[error("currency must be three uppercase letters")]
    Currency,
    #[error("quantity must be between 1 and the per-customer limit")]
    Quantity,
}

impl Currency {
    pub fn parse(value: &str) -> Result<Self, MoneyError> {
        let valid = value.len() == 3 && value.bytes().all(|byte| byte.is_ascii_uppercase());
        if valid {
            Ok(Self(value.to_owned()))
        } else {
            Err(MoneyError::Currency)
        }
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl Quantity {
    pub fn parse(value: u32, max_per_customer: u8) -> Result<Self, MoneyError> {
        let bounded = u8::try_from(value)
            .ok()
            .filter(|v| (1..=max_per_customer).contains(v));
        bounded.map(Self).ok_or(MoneyError::Quantity)
    }

    #[must_use]
    pub fn get(self) -> u8 {
        self.0
    }

    #[must_use]
    pub fn amount_minor(self, unit_price_minor: i64) -> Option<i64> {
        unit_price_minor.checked_mul(i64::from(self.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn currency_needs_three_uppercase_letters() {
        assert!(Currency::parse("USD").is_ok());
        for bad in ["usd", "US", "USDX", "U5D", ""] {
            assert_eq!(Currency::parse(bad), Err(MoneyError::Currency));
        }
    }

    #[test]
    fn quantity_is_bounded_by_the_customer_limit() {
        assert_eq!(Quantity::parse(2, 2).map(Quantity::get), Ok(2));
        assert_eq!(Quantity::parse(0, 2), Err(MoneyError::Quantity));
        assert_eq!(Quantity::parse(3, 2), Err(MoneyError::Quantity));
        assert_eq!(Quantity::parse(300, 10), Err(MoneyError::Quantity));
    }

    #[test]
    fn amount_is_quantity_times_price_without_overflow() -> Result<(), MoneyError> {
        assert_eq!(Quantity::parse(3, 10)?.amount_minor(2500), Some(7500));
        assert_eq!(Quantity::parse(2, 10)?.amount_minor(i64::MAX), None);
        Ok(())
    }
}
