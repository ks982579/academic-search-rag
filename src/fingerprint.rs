//! SHA-256 fingerprints. The only module that imports `sha2`.

use sha2::{Digest, Sha256};

/// Lower-case hex SHA-256 over the parts. Each part is length-prefixed so that
/// `["ab", "c"]` and `["a", "bc"]` cannot give the same fingerprint.
pub fn sha256_hex(parts: &[&[u8]]) -> String {
    let mut hasher = Sha256::new();
    for part in parts {
        hasher.update((part.len() as u64).to_be_bytes());
        hasher.update(part);
    }
    hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_64_lower_case_hex_characters() {
        let hash: String = sha256_hex(&[b"abc"]);
        assert_eq!(hash.len(), 64);
        assert!(
            hash.chars()
                .all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c))
        );
    }

    #[test]
    fn same_parts_same_hash() {
        assert_eq!(sha256_hex(&[b"a", b"b"]), sha256_hex(&[b"a", b"b"]));
    }

    #[test]
    fn part_boundaries_matter() {
        assert_ne!(sha256_hex(&[b"ab", b"c"]), sha256_hex(&[b"a", b"bc"]));
        assert_ne!(sha256_hex(&[]), sha256_hex(&[b""]));
        assert_ne!(sha256_hex(&[b"", b"a"]), sha256_hex(&[b"a", b""]));
    }
}
