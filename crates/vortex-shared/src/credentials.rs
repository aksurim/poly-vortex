use core::fmt;

#[derive(Clone, PartialEq, Eq)]
pub struct SecretValue(String);

impl SecretValue {
    const MASK: &'static str = "[REDACTED]";

    pub fn new(value: String, field: CredentialField) -> Result<Self, CredentialError> {
        if value.trim().is_empty() {
            return Err(CredentialError::Empty(field));
        }

        Ok(Self(value))
    }

    pub fn expose_for_signing_boundary(&self) -> &str {
        &self.0
    }

    pub fn masked(&self) -> &'static str {
        Self::MASK
    }
}

impl fmt::Debug for SecretValue {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(Self::MASK)
    }
}

impl fmt::Display for SecretValue {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(Self::MASK)
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct BotCredentials {
    pub bot_id: String,
    pub public_address: String,
    pub private_key: SecretValue,
    pub api_key: SecretValue,
    pub api_secret: SecretValue,
    pub api_passphrase: SecretValue,
}

impl BotCredentials {
    pub fn validate(raw: RawBotCredentials) -> Result<Self, CredentialError> {
        let bot_id = require_non_empty(raw.bot_id, CredentialField::BotId)?;
        let public_address = require_non_empty(raw.public_address, CredentialField::PublicAddress)?;

        Ok(Self {
            bot_id,
            public_address,
            private_key: SecretValue::new(
                require(raw.private_key, CredentialField::PrivateKey)?,
                CredentialField::PrivateKey,
            )?,
            api_key: SecretValue::new(
                require(raw.api_key, CredentialField::ApiKey)?,
                CredentialField::ApiKey,
            )?,
            api_secret: SecretValue::new(
                require(raw.api_secret, CredentialField::ApiSecret)?,
                CredentialField::ApiSecret,
            )?,
            api_passphrase: SecretValue::new(
                require(raw.api_passphrase, CredentialField::ApiPassphrase)?,
                CredentialField::ApiPassphrase,
            )?,
        })
    }

    pub fn validate_for_bot(
        raw: RawBotCredentials,
        expected_bot_id: &str,
    ) -> Result<Self, CredentialError> {
        let credentials = Self::validate(raw)?;

        if credentials.bot_id != expected_bot_id {
            return Err(CredentialError::BotIdMismatch);
        }

        Ok(credentials)
    }
}

impl fmt::Debug for BotCredentials {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("BotCredentials")
            .field("bot_id", &self.bot_id)
            .field("public_address", &self.public_address)
            .field("private_key", &self.private_key)
            .field("api_key", &self.api_key)
            .field("api_secret", &self.api_secret)
            .field("api_passphrase", &self.api_passphrase)
            .finish()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RawBotCredentials {
    pub bot_id: Option<String>,
    pub public_address: Option<String>,
    pub private_key: Option<String>,
    pub api_key: Option<String>,
    pub api_secret: Option<String>,
    pub api_passphrase: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CredentialField {
    BotId,
    PublicAddress,
    PrivateKey,
    ApiKey,
    ApiSecret,
    ApiPassphrase,
}

impl fmt::Display for CredentialField {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::BotId => "bot_id",
            Self::PublicAddress => "public_address",
            Self::PrivateKey => "private_key",
            Self::ApiKey => "api_key",
            Self::ApiSecret => "api_secret",
            Self::ApiPassphrase => "api_passphrase",
        };

        formatter.write_str(message)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CredentialError {
    Missing(CredentialField),
    Empty(CredentialField),
    BotIdMismatch,
}

impl fmt::Display for CredentialError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing(field) => write!(formatter, "missing required credential field: {field}"),
            Self::Empty(field) => write!(formatter, "empty credential field: {field}"),
            Self::BotIdMismatch => {
                formatter.write_str("credential bot_id does not match target bot")
            }
        }
    }
}

impl core::error::Error for CredentialError {}

fn require(value: Option<String>, field: CredentialField) -> Result<String, CredentialError> {
    value.ok_or(CredentialError::Missing(field))
}

fn require_non_empty(
    value: Option<String>,
    field: CredentialField,
) -> Result<String, CredentialError> {
    let value = require(value, field)?;

    if value.trim().is_empty() {
        return Err(CredentialError::Empty(field));
    }

    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::{BotCredentials, CredentialError, CredentialField, RawBotCredentials, SecretValue};

    #[test]
    fn accepts_complete_credentials_for_expected_bot() {
        let credentials = BotCredentials::validate_for_bot(valid_raw_credentials(), "bot-001")
            .expect("valid credentials should pass");

        assert_eq!(credentials.bot_id, "bot-001");
        assert_eq!(
            credentials.public_address,
            "0x0000000000000000000000000000000000000001"
        );
        assert_eq!(credentials.private_key.masked(), "[REDACTED]");
    }

    #[test]
    fn rejects_missing_secret() {
        let error = BotCredentials::validate(RawBotCredentials {
            api_secret: None,
            ..valid_raw_credentials()
        })
        .expect_err("missing api secret must fail");

        assert_eq!(error, CredentialError::Missing(CredentialField::ApiSecret));
    }

    #[test]
    fn rejects_empty_secret() {
        let error = BotCredentials::validate(RawBotCredentials {
            private_key: Some(" ".to_owned()),
            ..valid_raw_credentials()
        })
        .expect_err("empty private key must fail");

        assert_eq!(error, CredentialError::Empty(CredentialField::PrivateKey));
    }

    #[test]
    fn rejects_credentials_for_different_bot() {
        let error = BotCredentials::validate_for_bot(valid_raw_credentials(), "bot-002")
            .expect_err("bot mismatch must fail");

        assert_eq!(error, CredentialError::BotIdMismatch);
    }

    #[test]
    fn debug_output_masks_all_secrets() {
        let credentials = BotCredentials::validate(valid_raw_credentials())
            .expect("valid credentials should pass");
        let debug_output = format!("{credentials:?}");

        assert!(debug_output.contains("[REDACTED]"));
        assert!(!debug_output.contains("private-key-test-value"));
        assert!(!debug_output.contains("api-key-test-value"));
        assert!(!debug_output.contains("api-secret-test-value"));
        assert!(!debug_output.contains("api-passphrase-test-value"));
    }

    #[test]
    fn display_output_masks_secret_value() {
        let secret = SecretValue::new(
            "private-key-test-value".to_owned(),
            CredentialField::PrivateKey,
        )
        .expect("secret should be valid");

        assert_eq!(secret.to_string(), "[REDACTED]");
        assert_eq!(format!("{secret:?}"), "[REDACTED]");
    }

    fn valid_raw_credentials() -> RawBotCredentials {
        RawBotCredentials {
            bot_id: Some("bot-001".to_owned()),
            public_address: Some("0x0000000000000000000000000000000000000001".to_owned()),
            private_key: Some("private-key-test-value".to_owned()),
            api_key: Some("api-key-test-value".to_owned()),
            api_secret: Some("api-secret-test-value".to_owned()),
            api_passphrase: Some("api-passphrase-test-value".to_owned()),
        }
    }
}
