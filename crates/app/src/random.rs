pub trait Random: Send + Sync {
    fn bytes(&self) -> [u8; 32];
}

#[must_use]
pub fn to_hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut text = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        text.push(char::from(DIGITS[usize::from(byte >> 4)]));
        text.push(char::from(DIGITS[usize::from(byte & 0x0f)]));
    }
    text
}

#[must_use]
pub fn new_id(random: &dyn Random) -> String {
    let mut bytes = random.bytes();
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let text = to_hex(&bytes[..16]);
    format!(
        "{}-{}-{}-{}-{}",
        &text[0..8],
        &text[8..12],
        &text[12..16],
        &text[16..20],
        &text[20..32]
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fixed;

    impl Random for Fixed {
        fn bytes(&self) -> [u8; 32] {
            [0xff; 32]
        }
    }

    #[test]
    fn ids_are_formatted_as_version_four_uuids() {
        assert_eq!(new_id(&Fixed), "ffffffff-ffff-4fff-bfff-ffffffffffff");
    }

    struct Zeros;

    impl Random for Zeros {
        fn bytes(&self) -> [u8; 32] {
            [0x00; 32]
        }
    }

    #[test]
    fn zero_bytes_still_set_uuid_version_and_variant_bits() {
        assert_eq!(new_id(&Zeros), "00000000-0000-4000-8000-000000000000");
    }

    #[test]
    fn to_hex_encodes_empty_and_mixed_bytes_in_lowercase() {
        assert_eq!(to_hex(&[]), "");
        assert_eq!(to_hex(&[0x00, 0x09, 0x0a, 0x5f, 0xff]), "00090a5fff");
    }
}
