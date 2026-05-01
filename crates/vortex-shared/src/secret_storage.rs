use core::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EncryptionAlgorithm {
    Aes256Gcm,
}

impl EncryptionAlgorithm {
    pub const AES_256_GCM: &'static str = "AES-256-GCM";

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Aes256Gcm => Self::AES_256_GCM,
        }
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct ExternalKeyReference(String);

impl ExternalKeyReference {
    pub fn new(value: String) -> Result<Self, SecretStorageError> {
        if value.trim().is_empty() {
            return Err(SecretStorageError::MissingExternalKeyReference);
        }

        if looks_like_repo_path(&value) {
            return Err(SecretStorageError::RepositoryKeyReference);
        }

        Ok(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for ExternalKeyReference {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("[EXTERNAL_KEY_REFERENCE]")
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct EncryptedSecretRecord {
    pub bot_id: String,
    pub algorithm: EncryptionAlgorithm,
    pub external_key_reference: ExternalKeyReference,
    pub nonce: Vec<u8>,
    pub ciphertext: Vec<u8>,
    pub auth_tag: Vec<u8>,
}

impl EncryptedSecretRecord {
    pub const AES_GCM_NONCE_LEN: usize = 12;
    pub const AES_GCM_AUTH_TAG_LEN: usize = 16;

    pub fn validate(raw: RawEncryptedSecretRecord) -> Result<Self, SecretStorageError> {
        let bot_id = require_non_empty(raw.bot_id, SecretStorageField::BotId)?;
        let algorithm = require(raw.algorithm, SecretStorageField::Algorithm)?;

        if algorithm != EncryptionAlgorithm::Aes256Gcm {
            return Err(SecretStorageError::UnsupportedAlgorithm);
        }

        let external_key_reference = ExternalKeyReference::new(require(
            raw.external_key_reference,
            SecretStorageField::ExternalKeyReference,
        )?)?;
        let nonce = require_non_empty_bytes(raw.nonce, SecretStorageField::Nonce)?;
        let ciphertext = require_non_empty_bytes(raw.ciphertext, SecretStorageField::Ciphertext)?;
        let auth_tag = require_non_empty_bytes(raw.auth_tag, SecretStorageField::AuthTag)?;

        if nonce.len() != Self::AES_GCM_NONCE_LEN {
            return Err(SecretStorageError::InvalidNonceLength);
        }

        if auth_tag.len() != Self::AES_GCM_AUTH_TAG_LEN {
            return Err(SecretStorageError::InvalidAuthTagLength);
        }

        Ok(Self {
            bot_id,
            algorithm,
            external_key_reference,
            nonce,
            ciphertext,
            auth_tag,
        })
    }

    pub fn validate_for_bot(
        raw: RawEncryptedSecretRecord,
        expected_bot_id: &str,
    ) -> Result<Self, SecretStorageError> {
        let record = Self::validate(raw)?;

        if record.bot_id != expected_bot_id {
            return Err(SecretStorageError::BotIdMismatch);
        }

        Ok(record)
    }
}

impl fmt::Debug for EncryptedSecretRecord {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("EncryptedSecretRecord")
            .field("bot_id", &self.bot_id)
            .field("algorithm", &self.algorithm.as_str())
            .field("external_key_reference", &self.external_key_reference)
            .field("nonce", &"[ENCRYPTED_NONCE]")
            .field("ciphertext", &"[ENCRYPTED_SECRET]")
            .field("auth_tag", &"[ENCRYPTED_AUTH_TAG]")
            .finish()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RawEncryptedSecretRecord {
    pub bot_id: Option<String>,
    pub algorithm: Option<EncryptionAlgorithm>,
    pub external_key_reference: Option<String>,
    pub nonce: Option<Vec<u8>>,
    pub ciphertext: Option<Vec<u8>>,
    pub auth_tag: Option<Vec<u8>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SecretStorageField {
    BotId,
    Algorithm,
    ExternalKeyReference,
    Nonce,
    Ciphertext,
    AuthTag,
}

impl fmt::Display for SecretStorageField {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::BotId => "bot_id",
            Self::Algorithm => "algorithm",
            Self::ExternalKeyReference => "external_key_reference",
            Self::Nonce => "nonce",
            Self::Ciphertext => "ciphertext",
            Self::AuthTag => "auth_tag",
        };

        formatter.write_str(message)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SecretStorageError {
    Missing(SecretStorageField),
    Empty(SecretStorageField),
    UnsupportedAlgorithm,
    MissingExternalKeyReference,
    RepositoryKeyReference,
    InvalidNonceLength,
    InvalidAuthTagLength,
    BotIdMismatch,
}

impl fmt::Display for SecretStorageError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing(field) => write!(formatter, "missing encrypted secret field: {field}"),
            Self::Empty(field) => write!(formatter, "empty encrypted secret field: {field}"),
            Self::UnsupportedAlgorithm => {
                formatter.write_str("encrypted secret requires AES-256-GCM")
            }
            Self::MissingExternalKeyReference => {
                formatter.write_str("external encryption key reference is required")
            }
            Self::RepositoryKeyReference => {
                formatter.write_str("encryption key reference must be outside the repository")
            }
            Self::InvalidNonceLength => formatter.write_str("invalid AES-256-GCM nonce length"),
            Self::InvalidAuthTagLength => {
                formatter.write_str("invalid AES-256-GCM auth tag length")
            }
            Self::BotIdMismatch => {
                formatter.write_str("encrypted secret bot_id does not match target bot")
            }
        }
    }
}

impl core::error::Error for SecretStorageError {}

fn require<T>(value: Option<T>, field: SecretStorageField) -> Result<T, SecretStorageError> {
    value.ok_or(SecretStorageError::Missing(field))
}

fn require_non_empty(
    value: Option<String>,
    field: SecretStorageField,
) -> Result<String, SecretStorageError> {
    let value = require(value, field)?;

    if value.trim().is_empty() {
        return Err(SecretStorageError::Empty(field));
    }

    Ok(value)
}

fn require_non_empty_bytes(
    value: Option<Vec<u8>>,
    field: SecretStorageField,
) -> Result<Vec<u8>, SecretStorageError> {
    let value = require(value, field)?;

    if value.is_empty() {
        return Err(SecretStorageError::Empty(field));
    }

    Ok(value)
}

fn looks_like_repo_path(value: &str) -> bool {
    value.starts_with("./")
        || value.starts_with("../")
        || value.starts_with(".\\")
        || value.starts_with("..\\")
        || value.contains("polyvortex_rust")
}

#[cfg(test)]
mod tests {
    use super::{
        EncryptedSecretRecord, EncryptionAlgorithm, RawEncryptedSecretRecord, SecretStorageError,
        SecretStorageField,
    };

    #[test]
    fn accepts_valid_aes_256_gcm_encrypted_secret_for_expected_bot() {
        let record = EncryptedSecretRecord::validate_for_bot(valid_raw_record(), "bot-001")
            .expect("valid encrypted secret should load");

        assert_eq!(record.bot_id, "bot-001");
        assert_eq!(record.algorithm.as_str(), "AES-256-GCM");
        assert_eq!(
            record.external_key_reference.as_str(),
            "kms://aksurim/prod/bot-001"
        );
    }

    #[test]
    fn rejects_corrupted_secret_with_invalid_auth_tag() {
        let error = EncryptedSecretRecord::validate(RawEncryptedSecretRecord {
            auth_tag: Some(vec![9; 8]),
            ..valid_raw_record()
        })
        .expect_err("invalid auth tag must fail");

        assert_eq!(error, SecretStorageError::InvalidAuthTagLength);
    }

    #[test]
    fn rejects_empty_ciphertext() {
        let error = EncryptedSecretRecord::validate(RawEncryptedSecretRecord {
            ciphertext: Some(Vec::new()),
            ..valid_raw_record()
        })
        .expect_err("empty ciphertext must fail");

        assert_eq!(
            error,
            SecretStorageError::Empty(SecretStorageField::Ciphertext)
        );
    }

    #[test]
    fn rejects_repository_key_reference() {
        let error = EncryptedSecretRecord::validate(RawEncryptedSecretRecord {
            external_key_reference: Some("./keys/local.key".to_owned()),
            ..valid_raw_record()
        })
        .expect_err("repository key reference must fail");

        assert_eq!(error, SecretStorageError::RepositoryKeyReference);
    }

    #[test]
    fn rejects_record_for_different_bot() {
        let error = EncryptedSecretRecord::validate_for_bot(valid_raw_record(), "bot-002")
            .expect_err("bot mismatch must fail");

        assert_eq!(error, SecretStorageError::BotIdMismatch);
    }

    #[test]
    fn debug_output_does_not_expose_encrypted_material() {
        let record =
            EncryptedSecretRecord::validate(valid_raw_record()).expect("record should be valid");
        let debug_output = format!("{record:?}");

        assert!(debug_output.contains("[ENCRYPTED_SECRET]"));
        assert!(!debug_output.contains("1, 2, 3"));
        assert!(!debug_output.contains("9, 9, 9"));
    }

    fn valid_raw_record() -> RawEncryptedSecretRecord {
        RawEncryptedSecretRecord {
            bot_id: Some("bot-001".to_owned()),
            algorithm: Some(EncryptionAlgorithm::Aes256Gcm),
            external_key_reference: Some("kms://aksurim/prod/bot-001".to_owned()),
            nonce: Some(vec![1; EncryptedSecretRecord::AES_GCM_NONCE_LEN]),
            ciphertext: Some(vec![2, 3, 5, 7, 11, 13, 17, 19]),
            auth_tag: Some(vec![9; EncryptedSecretRecord::AES_GCM_AUTH_TAG_LEN]),
        }
    }
}
