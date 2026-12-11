use time::OffsetDateTime;

use crate::{Currency, HoldState};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HoldFacts {
    pub state: HoldState,
    pub expires_at: OffsetDateTime,
    pub amount_minor: i64,
    pub currency: Currency,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaymentFacts {
    pub amount_minor: i64,
    pub currency: Currency,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SuccessOutcome {
    Confirmed,
    AlreadyConfirmed,
    LatePayment,
    AmountMismatch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FailureOutcome {
    Failed,
    Ignored,
}

#[must_use]
pub fn decide_success(
    hold: &HoldFacts,
    payment: &PaymentFacts,
    now: OffsetDateTime,
) -> SuccessOutcome {
    match hold.state {
        HoldState::Confirmed => SuccessOutcome::AlreadyConfirmed,
        HoldState::Expired | HoldState::Released | HoldState::Failed => SuccessOutcome::LatePayment,
        HoldState::Held if now >= hold.expires_at => SuccessOutcome::LatePayment,
        HoldState::Held
            if payment.amount_minor != hold.amount_minor || payment.currency != hold.currency =>
        {
            SuccessOutcome::AmountMismatch
        }
        HoldState::Held => SuccessOutcome::Confirmed,
    }
}

#[must_use]
pub fn decide_failure(state: HoldState) -> FailureOutcome {
    if state == HoldState::Held {
        FailureOutcome::Failed
    } else {
        FailureOutcome::Ignored
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::datetime;

    const DEADLINE: OffsetDateTime = datetime!(2030-01-01 0:03 UTC);

    fn hold(state: HoldState) -> Result<HoldFacts, crate::MoneyError> {
        Ok(HoldFacts {
            state,
            expires_at: DEADLINE,
            amount_minor: 5000,
            currency: Currency::parse("USD")?,
        })
    }

    fn payment(amount_minor: i64, currency: &str) -> Result<PaymentFacts, crate::MoneyError> {
        Ok(PaymentFacts {
            amount_minor,
            currency: Currency::parse(currency)?,
        })
    }

    #[test]
    fn matching_payment_before_the_deadline_confirms() -> Result<(), crate::MoneyError> {
        let before = datetime!(2030-01-01 0:02:59 UTC);
        let outcome = decide_success(&hold(HoldState::Held)?, &payment(5000, "USD")?, before);
        assert_eq!(outcome, SuccessOutcome::Confirmed);
        Ok(())
    }

    #[test]
    fn payment_at_or_after_the_deadline_is_late_even_if_expiry_is_not_yet_applied()
    -> Result<(), crate::MoneyError> {
        let outcome = decide_success(&hold(HoldState::Held)?, &payment(5000, "USD")?, DEADLINE);
        assert_eq!(outcome, SuccessOutcome::LatePayment);
        let after = DEADLINE + time::Duration::nanoseconds(1);
        assert_eq!(
            decide_success(&hold(HoldState::Held)?, &payment(4999, "EUR")?, after),
            SuccessOutcome::LatePayment
        );
        let one_ns_before = DEADLINE - time::Duration::nanoseconds(1);
        assert_eq!(
            decide_success(
                &hold(HoldState::Held)?,
                &payment(5000, "USD")?,
                one_ns_before
            ),
            SuccessOutcome::Confirmed
        );
        Ok(())
    }

    #[test]
    fn confirmed_hold_reports_already_confirmed_even_after_deadline()
    -> Result<(), crate::MoneyError> {
        let after = DEADLINE + time::Duration::seconds(600);
        let outcome = decide_success(&hold(HoldState::Confirmed)?, &payment(1, "EUR")?, after);
        assert_eq!(outcome, SuccessOutcome::AlreadyConfirmed);
        Ok(())
    }

    #[test]
    fn wrong_amount_or_currency_is_a_mismatch() -> Result<(), crate::MoneyError> {
        let now = datetime!(2030-01-01 0:01 UTC);
        let held = hold(HoldState::Held)?;
        assert_eq!(
            decide_success(&held, &payment(4999, "USD")?, now),
            SuccessOutcome::AmountMismatch
        );
        assert_eq!(
            decide_success(&held, &payment(5000, "EUR")?, now),
            SuccessOutcome::AmountMismatch
        );
        Ok(())
    }

    #[test]
    fn non_held_holds_never_confirm() -> Result<(), crate::MoneyError> {
        let now = datetime!(2030-01-01 0:01 UTC);
        let same = payment(5000, "USD")?;
        assert_eq!(
            decide_success(&hold(HoldState::Confirmed)?, &same, now),
            SuccessOutcome::AlreadyConfirmed
        );
        for state in [HoldState::Expired, HoldState::Released, HoldState::Failed] {
            assert_eq!(
                decide_success(&hold(state)?, &same, now),
                SuccessOutcome::LatePayment
            );
        }
        Ok(())
    }

    #[test]
    fn failure_only_applies_to_held_holds() {
        assert_eq!(decide_failure(HoldState::Held), FailureOutcome::Failed);
        for state in [
            HoldState::Confirmed,
            HoldState::Expired,
            HoldState::Released,
            HoldState::Failed,
        ] {
            assert_eq!(decide_failure(state), FailureOutcome::Ignored);
        }
    }
}
