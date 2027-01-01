use std::path::Path;

/// Decode strict RFC 4648 base64 (standard alphabet, optional final padding).
/// Returns `None` when any non-base64 byte or invalid padding is present.
fn decode_base64(input: &[u8]) -> Option<Vec<u8>> {
    fn value(byte: u8) -> Option<u8> {
        match byte {
            b'A'..=b'Z' => Some(byte - b'A'),
            b'a'..=b'z' => Some(byte - b'a' + 26),
            b'0'..=b'9' => Some(byte - b'0' + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    }

    if input.is_empty() { return Some(Vec::new()); }
    if input.len() % 4 == 1 { return None; }

    let first_padding = input.iter().position(|&b| b == b'=');
    let data_len = first_padding.unwrap_or(input.len());
    if input[data_len..].iter().any(|&b| b != b'=') { return None; }
    let padding = input.len() - data_len;
    if padding > 2 || (padding != 0 && input.len() % 4 != 0) { return None; }
    if (padding == 1 && data_len % 4 != 3) || (padding == 2 && data_len % 4 != 2) { return None; }

    let mut output = Vec::with_capacity(data_len.saturating_mul(3) / 4 + 2);
    let mut accumulator = 0u32;
    let mut bits = 0u8;
    for &byte in &input[..data_len] {
        accumulator = (accumulator << 6) | value(byte)? as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            output.push((accumulator >> bits) as u8);
        }
    }
    if bits > 0 && (accumulator & ((1u32 << bits) - 1)) != 0 { return None; }
    Some(output)
}

pub fn decompile_no_io<T>(bytecode: T, encode_key: u8) -> String
where
    T: Into<Vec<u8>>,
{
    let mut bytecode = bytecode.into();
    // `base64` wraps its output and ends it with a newline
    let text = bytecode
        .iter()
        .copied()
        .filter(|byte| !byte.is_ascii_whitespace())
        .collect::<Vec<_>>();
    if let Some(decoded) = decode_base64(&text) {
        if !decoded.is_empty() { bytecode = decoded; }
    }
    luau_lifter::decompile_bytecode(&bytecode, encode_key)
}

pub fn decompile(input: &Path, output: &Path, encode_key: u8) -> Result<(), std::io::Error> {
    let bytecode = std::fs::read(input)?;
    let mut out = decompile_no_io(bytecode, encode_key);
    if !out.ends_with('\n') {
        out.push('\n');
    }
    std::fs::write(output, out)
}

#[cfg(test)]
mod tests {
    use super::decode_base64;

    #[test]
    fn decodes_standard_base64() {
        assert_eq!(decode_base64(b"SGVsbG8="), Some(b"Hello".to_vec()));
        assert_eq!(decode_base64(b"TWE="), Some(b"Ma".to_vec()));
        assert_eq!(decode_base64(b"TQ=="), Some(b"M".to_vec()));
        assert_eq!(decode_base64(b"SGV sbG8="), None);
    }

    #[test]
    fn rejects_invalid_base64() {
        assert_eq!(decode_base64(b"SGVsbG8!"), None);
        assert_eq!(decode_base64(b"A"), None);
        assert_eq!(decode_base64(b"TQ="), None);
        assert_eq!(decode_base64(b"TQ==AAAA"), None);
    }
}
