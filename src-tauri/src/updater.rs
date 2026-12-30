use crate::error::AppError;
use sha2::{Digest, Sha256};

pub fn verify_bytes(bytes: &[u8], expected: &str) -> Result<(), AppError> {
    if bytes.is_empty() {
        return Err(AppError::update("更新ファイルが空です。"));
    }
    let wanted = expected
        .split_whitespace()
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    if wanted.len() != 64 || !wanted.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(AppError::update("SHA-256テキストの形式が不正です。"));
    }
    let actual = hex::encode(Sha256::digest(bytes));
    if actual == wanted {
        Ok(())
    } else {
        Err(AppError::update("更新ファイルのSHA-256が一致しません。"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verifies_sha256_and_rejects_empty_or_mismatch() {
        let digest = hex::encode(Sha256::digest(b"installer"));
        assert!(verify_bytes(b"installer", &digest).is_ok());
        assert!(verify_bytes(b"installer", &"0".repeat(64)).is_err());
        assert!(verify_bytes(b"", &digest).is_err());
    }
}
