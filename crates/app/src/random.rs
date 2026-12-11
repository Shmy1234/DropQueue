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
}
