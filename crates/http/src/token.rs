use dropqueue_app::time::OffsetDateTime;
use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;

use dropqueue_app::to_hex;

use crate::error::ApiError;

const LIFETIME_SECONDS: i64 = 24 * 3600;

#[derive(Clone)]
pub struct Tokens {
    secret: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Claims {
    pub drop_id: String,
    pub entry_id: String,
}

fn from_hex(text: &str) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(2)
        || !text
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
    {
        return None;
    }
    (0..text.len())
        .step_by(2)
        .map(|index| u8::from_str_radix(&text[index..index + 2], 16).ok())
        .collect()
}

impl Tokens {
    #[must_use]
    pub fn new(secret: &str) -> Self {
        Self {
            secret: secret.as_bytes().to_vec(),
        }
    }

    fn mac(&self) -> Option<Hmac<Sha256>> {
        Hmac::<Sha256>::new_from_slice(&self.secret).ok()
    }

    #[must_use]
    pub fn issue(&self, claims: &Claims, now: OffsetDateTime) -> String {
        let expires = now.unix_timestamp() + LIFETIME_SECONDS;
        let payload = format!("{}|{}|{expires}", claims.drop_id, claims.entry_id);
        let mut signature = Vec::new();
        if let Some(mut mac) = self.mac() {
            mac.update(payload.as_bytes());
            signature = mac.finalize().into_bytes().to_vec();
        }
        format!("{}.{}", to_hex(payload.as_bytes()), to_hex(&signature))
    }

    pub fn verify(&self, token: &str, now: OffsetDateTime) -> Result<Claims, ApiError> {
        self.parse(token, now).ok_or_else(ApiError::unauthenticated)
    }

    fn parse(&self, token: &str, now: OffsetDateTime) -> Option<Claims> {
        let (payload_hex, signature_hex) = token.split_once('.')?;
        let payload = from_hex(payload_hex)?;
        let signature = from_hex(signature_hex)?;
        let mut mac = self.mac()?;
        mac.update(&payload);
        mac.verify_slice(&signature).ok()?;
        let text = String::from_utf8(payload).ok()?;
        let mut parts = text.split('|');
        let (drop_id, entry_id, expires) = (parts.next()?, parts.next()?, parts.next()?);
        if now.unix_timestamp() >= expires.parse::<i64>().ok()? {
            return None;
        }
        Some(Claims {
            drop_id: drop_id.to_owned(),
            entry_id: entry_id.to_owned(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn claims() -> Claims {
        Claims {
            drop_id: "d".to_owned(),
            entry_id: "e".to_owned(),
        }
    }

    #[test]
    fn a_fresh_token_verifies_and_expires_after_a_day() {
        let tokens = Tokens::new("secret");
        let start = OffsetDateTime::from_unix_timestamp(1_893_456_060)
            .unwrap_or(OffsetDateTime::UNIX_EPOCH);
        let token = tokens.issue(&claims(), start);
        assert_eq!(tokens.verify(&token, start).ok(), Some(claims()));
        let later = start + dropqueue_app::time::Duration::seconds(24 * 3600);
        assert!(tokens.verify(&token, later).is_err());
    }

    #[test]
    fn upper_case_variants_of_a_valid_token_are_refused() {
        let start = OffsetDateTime::from_unix_timestamp(1_893_456_060)
            .unwrap_or(OffsetDateTime::UNIX_EPOCH);
        let tokens = Tokens::new("secret");
        let token = tokens.issue(&claims(), start);
        assert!(tokens.verify(&token.to_uppercase(), start).is_err());
    }

    #[test]
    fn a_tampered_or_foreign_token_is_refused() {
        let start = OffsetDateTime::from_unix_timestamp(1_893_456_060)
            .unwrap_or(OffsetDateTime::UNIX_EPOCH);
        let token = Tokens::new("secret").issue(&claims(), start);
        assert!(Tokens::new("other").verify(&token, start).is_err());
        let mut tampered = token.clone();
        tampered.replace_range(2..3, "f");
        assert!(Tokens::new("secret").verify(&tampered, start).is_err() || tampered == token);
        assert!(Tokens::new("secret").verify("garbage", start).is_err());
    }

    #[test]
    fn token_is_valid_one_second_before_expiry_and_refused_on_malformed_shapes() {
        let start = OffsetDateTime::from_unix_timestamp(1_893_456_060)
            .unwrap_or(OffsetDateTime::UNIX_EPOCH);
        let tokens = Tokens::new("secret");
        let issued = tokens.issue(&claims(), start);
        assert_eq!(tokens.issue(&claims(), start), issued);

        let one_before = start + dropqueue_app::time::Duration::seconds(24 * 3600 - 1);
        assert_eq!(tokens.verify(&issued, one_before), Ok(claims()));

        let truncated = &issued[..issued.len() - 2];
        for malformed in [
            "",
            ".",
            "abc.def",
            "61.00",
            truncated,
            &format!("{issued}.00"),
            &format!("0{issued}"),
        ] {
            assert_eq!(
                tokens.verify(malformed, start),
                Err(ApiError::unauthenticated())
            );
        }
    }
}
