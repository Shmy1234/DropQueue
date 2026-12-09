use sha2::{Digest, Sha256};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seed([u8; 32]);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeedCommitment([u8; 32]);

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SeedError {
    #[error("seed must be 64 hexadecimal characters")]
    Format,
}

impl Seed {
    #[must_use]
    pub fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    pub fn parse(value: &str) -> Result<Self, SeedError> {
        let mut bytes = [0_u8; 32];
        if value.len() != 64 {
            return Err(SeedError::Format);
        }
        hex::decode_to_slice(value, &mut bytes).map_err(|_| SeedError::Format)?;
        Ok(Self(bytes))
    }

    #[must_use]
    pub fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }

    #[must_use]
    pub fn to_hex(&self) -> String {
        hex::encode(self.0)
    }

    #[must_use]
    pub fn commitment(&self) -> SeedCommitment {
        SeedCommitment(Sha256::digest(self.0).into())
    }
}

impl SeedCommitment {
    #[must_use]
    pub fn to_hex(&self) -> String {
        hex::encode(self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SEED_A: &str = "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f";
    const SEED_A_COMMITMENT: &str =
        "630dcd2966c4336691125448bbb25b4ff412a49c732db2c8abc1b8581bd710dd";

    #[test]
    fn commitment_matches_independent_sha256_vector() -> Result<(), SeedError> {
        assert_eq!(
            Seed::parse(SEED_A)?.commitment().to_hex(),
            SEED_A_COMMITMENT
        );
        Ok(())
    }

    #[test]
    fn hex_round_trips() -> Result<(), SeedError> {
        assert_eq!(Seed::parse(SEED_A)?.to_hex(), SEED_A);
        Ok(())
    }

    #[test]
    fn rejects_wrong_length_and_non_hex() {
        assert_eq!(Seed::parse("00"), Err(SeedError::Format));
        assert_eq!(Seed::parse(&"g".repeat(64)), Err(SeedError::Format));
        assert_eq!(Seed::parse(&"é".repeat(32)), Err(SeedError::Format));
    }
}
