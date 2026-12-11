use axum::http::HeaderMap;
use axum::http::header::AUTHORIZATION;
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

use crate::error::ApiError;

#[derive(Clone)]
pub struct OperatorKey([u8; 32]);

impl OperatorKey {
    #[must_use]
    pub fn new(key: &str) -> Self {
        Self(Sha256::digest(key.as_bytes()).into())
    }

    fn matches(&self, candidate: &str) -> bool {
        let digest: [u8; 32] = Sha256::digest(candidate.as_bytes()).into();
        self.0.ct_eq(&digest).into()
    }

    pub fn authorize(&self, headers: &HeaderMap) -> Result<(), ApiError> {
        let presented = headers
            .get(AUTHORIZATION)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.strip_prefix("Bearer "));
        match presented {
            Some(candidate) if self.matches(candidate) => Ok(()),
            _ => Err(ApiError::unauthenticated()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderValue;

    fn headers_with(value: &str) -> Result<HeaderMap, axum::http::header::InvalidHeaderValue> {
        let mut headers = HeaderMap::new();
        headers.insert(AUTHORIZATION, HeaderValue::from_str(value)?);
        Ok(headers)
    }

    #[test]
    fn authorizes_exact_bearer_key_and_rejects_mismatches()
    -> Result<(), axum::http::header::InvalidHeaderValue> {
        let key = OperatorKey::new("op-secret-key");
        assert_eq!(
            key.authorize(&headers_with("Bearer op-secret-key")?),
            Ok(())
        );
        assert_eq!(
            key.authorize(&HeaderMap::new()),
            Err(ApiError::unauthenticated())
        );
        for bad in [
            "Bearer ",
            "Bearer op-secret-keY",
            "Bearer op-secret-key ",
            "Basic op-secret-key",
            "bearer op-secret-key",
            "op-secret-key",
        ] {
            assert_eq!(
                key.authorize(&headers_with(bad)?),
                Err(ApiError::unauthenticated())
            );
        }
        Ok(())
    }
}
