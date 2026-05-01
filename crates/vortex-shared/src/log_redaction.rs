use core::fmt;

pub const REDACTED: &str = "[REDACTED]";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SensitiveDataKind {
    PrivateKey,
    ApiKey,
    ApiSecret,
    ApiPassphrase,
    Signature,
    Token,
    BearerToken,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SensitiveValue {
    pub kind: SensitiveDataKind,
    pub value: String,
}

impl SensitiveValue {
    pub fn new(kind: SensitiveDataKind, value: String) -> Result<Self, LogRedactionError> {
        if value.trim().is_empty() {
            return Err(LogRedactionError::EmptySensitiveValue { kind });
        }

        Ok(Self { kind, value })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogRedactionError {
    EmptySensitiveValue { kind: SensitiveDataKind },
    SensitiveMaterialDetected { kind: SensitiveDataKind },
}

impl fmt::Display for LogRedactionError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptySensitiveValue { kind } => {
                write!(formatter, "sensitive value for {kind:?} is empty")
            }
            Self::SensitiveMaterialDetected { kind } => {
                write!(
                    formatter,
                    "sensitive material detected in log output: {kind:?}"
                )
            }
        }
    }
}

impl core::error::Error for LogRedactionError {}

pub fn redact_sensitive_text(input: &str, known_values: &[SensitiveValue]) -> String {
    let mut output = input.to_owned();

    for sensitive in known_values {
        if !sensitive.value.is_empty() {
            output = output.replace(&sensitive.value, REDACTED);
        }
    }

    output = redact_bearer_tokens(&output);
    output = redact_labeled_values(&output);
    output = redact_hex_secrets(&output);
    output = redact_uuid_values(&output);
    redact_long_decimal_tokens(&output)
}

pub fn ensure_redacted_text_safe(
    output: &str,
    known_values: &[SensitiveValue],
) -> Result<(), LogRedactionError> {
    for sensitive in known_values {
        if !sensitive.value.is_empty() && output.contains(&sensitive.value) {
            return Err(LogRedactionError::SensitiveMaterialDetected {
                kind: sensitive.kind,
            });
        }
    }

    if contains_hex_secret(output) {
        return Err(LogRedactionError::SensitiveMaterialDetected {
            kind: SensitiveDataKind::Signature,
        });
    }

    if contains_bearer_token(output) {
        return Err(LogRedactionError::SensitiveMaterialDetected {
            kind: SensitiveDataKind::BearerToken,
        });
    }

    if contains_unredacted_labeled_value(output) {
        return Err(LogRedactionError::SensitiveMaterialDetected {
            kind: SensitiveDataKind::Unknown,
        });
    }

    Ok(())
}

pub fn redact_and_validate_log_text(
    input: &str,
    known_values: &[SensitiveValue],
) -> Result<String, LogRedactionError> {
    let output = redact_sensitive_text(input, known_values);
    ensure_redacted_text_safe(&output, known_values)?;
    Ok(output)
}

fn redact_bearer_tokens(input: &str) -> String {
    let mut output = String::with_capacity(input.len());
    let mut index = 0;

    while let Some(relative_start) = input[index..].find("Bearer ") {
        let start = index + relative_start;
        output.push_str(&input[index..start]);
        output.push_str("Bearer ");

        let value_start = start + "Bearer ".len();
        let value_end = find_value_end(input, value_start);
        output.push_str(REDACTED);
        index = value_end;
    }

    output.push_str(&input[index..]);
    output
}

fn redact_labeled_values(input: &str) -> String {
    let labels = [
        "private_key",
        "api_key",
        "api_secret",
        "api_passphrase",
        "poly_signature",
        "signature",
        "token_id",
        "token",
        "auth_token",
    ];
    let mut output = input.to_owned();

    for label in labels {
        output = redact_label(&output, label);
    }

    output
}

fn redact_label(input: &str, label: &str) -> String {
    let lower_input = input.to_ascii_lowercase();
    let mut output = String::with_capacity(input.len());
    let mut index = 0;

    while let Some(relative_start) = lower_input[index..].find(label) {
        let start = index + relative_start;
        output.push_str(&input[index..start]);

        let separator_index = find_separator(input, start + label.len());
        let Some(separator_index) = separator_index else {
            output.push_str(&input[start..]);
            return output;
        };

        let value_start = skip_value_prefix(input, separator_index + 1);
        if input[value_start..].starts_with(REDACTED) {
            let value_end = value_start + REDACTED.len();
            output.push_str(&input[start..value_end]);
            index = value_end;
            continue;
        }

        let value_end = find_value_end(input, value_start);
        output.push_str(&input[start..value_start]);
        output.push_str(REDACTED);
        index = value_end;
    }

    output.push_str(&input[index..]);
    output
}

fn redact_hex_secrets(input: &str) -> String {
    let mut output = String::with_capacity(input.len());
    let mut index = 0;

    while let Some(relative_start) = input[index..].find("0x") {
        let start = index + relative_start;
        output.push_str(&input[index..start]);

        let value_end = find_hex_end(input, start + 2);
        let hex_len = value_end.saturating_sub(start + 2);
        if hex_len >= 64 {
            output.push_str(REDACTED);
            index = value_end;
        } else {
            output.push_str(&input[start..value_end]);
            index = value_end;
        }
    }

    output.push_str(&input[index..]);
    output
}

fn redact_uuid_values(input: &str) -> String {
    let mut output = String::with_capacity(input.len());
    let bytes = input.as_bytes();
    let mut index = 0;

    while index < input.len() {
        if index + 36 <= input.len() && is_uuid(&input[index..index + 36]) {
            let previous_boundary = index == 0 || !is_token_char(bytes[index - 1] as char);
            let next_boundary =
                index + 36 == input.len() || !is_token_char(bytes[index + 36] as char);

            if previous_boundary && next_boundary {
                output.push_str(REDACTED);
                index += 36;
                continue;
            }
        }

        output.push(bytes[index] as char);
        index += 1;
    }

    output
}

fn redact_long_decimal_tokens(input: &str) -> String {
    let mut output = String::with_capacity(input.len());
    let mut index = 0;
    let bytes = input.as_bytes();

    while index < input.len() {
        if (bytes[index] as char).is_ascii_digit() {
            let start = index;
            while index < input.len() && (bytes[index] as char).is_ascii_digit() {
                index += 1;
            }

            if index - start >= 20 {
                output.push_str(REDACTED);
            } else {
                output.push_str(&input[start..index]);
            }
        } else {
            output.push(bytes[index] as char);
            index += 1;
        }
    }

    output
}

fn contains_hex_secret(input: &str) -> bool {
    let mut index = 0;

    while let Some(relative_start) = input[index..].find("0x") {
        let start = index + relative_start;
        let value_end = find_hex_end(input, start + 2);
        if value_end.saturating_sub(start + 2) >= 64 {
            return true;
        }
        index = value_end;
    }

    false
}

fn contains_bearer_token(input: &str) -> bool {
    input
        .split("Bearer ")
        .skip(1)
        .any(|tail| !tail.starts_with(REDACTED) && !tail.trim().is_empty())
}

fn contains_unredacted_labeled_value(input: &str) -> bool {
    let lower_input = input.to_ascii_lowercase();
    let labels = [
        "private_key",
        "api_key",
        "api_secret",
        "api_passphrase",
        "poly_signature",
        "signature",
        "token_id",
        "auth_token",
    ];

    labels
        .iter()
        .any(|label| labeled_value_is_unredacted(input, &lower_input, label))
}

fn labeled_value_is_unredacted(input: &str, lower_input: &str, label: &str) -> bool {
    let mut index = 0;

    while let Some(relative_start) = lower_input[index..].find(label) {
        let start = index + relative_start;
        let separator_index = find_separator(input, start + label.len());
        let Some(separator_index) = separator_index else {
            return false;
        };

        let value_start = skip_value_prefix(input, separator_index + 1);
        let value_end = find_value_end(input, value_start);
        let value = input[value_start..value_end].trim_matches('"');

        if !value.is_empty() && value != REDACTED {
            return true;
        }

        index = value_end;
    }

    false
}

fn find_separator(input: &str, mut index: usize) -> Option<usize> {
    while index < input.len() {
        let character = input.as_bytes()[index] as char;
        if matches!(character, '=' | ':') {
            return Some(index);
        }
        if !matches!(character, ' ' | '\t' | '"') {
            return None;
        }
        index += 1;
    }

    None
}

fn skip_value_prefix(input: &str, mut index: usize) -> usize {
    while index < input.len() {
        let character = input.as_bytes()[index] as char;
        if !matches!(character, ' ' | '\t' | '"') {
            return index;
        }
        index += 1;
    }

    index
}

fn find_value_end(input: &str, mut index: usize) -> usize {
    while index < input.len() {
        let character = input.as_bytes()[index] as char;
        if matches!(character, ' ' | '\t' | '\r' | '\n' | ',' | ';' | '"' | '\'') {
            return index;
        }
        index += 1;
    }

    index
}

fn find_hex_end(input: &str, mut index: usize) -> usize {
    while index < input.len() {
        let character = input.as_bytes()[index] as char;
        if !character.is_ascii_hexdigit() {
            return index;
        }
        index += 1;
    }

    index
}

fn is_uuid(value: &str) -> bool {
    let bytes = value.as_bytes();
    if bytes.len() != 36 {
        return false;
    }

    for (index, byte) in bytes.iter().enumerate() {
        let character = *byte as char;
        if matches!(index, 8 | 13 | 18 | 23) {
            if character != '-' {
                return false;
            }
        } else if !character.is_ascii_hexdigit() {
            return false;
        }
    }

    true
}

fn is_token_char(character: char) -> bool {
    character.is_ascii_alphanumeric() || matches!(character, '_' | '-')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masks_known_sensitive_values_in_error_message() {
        let sensitive = [SensitiveValue::new(
            SensitiveDataKind::ApiSecret,
            "api-secret-test-value".to_string(),
        )
        .unwrap()];

        let output =
            redact_and_validate_log_text("request failed: api-secret-test-value", &sensitive)
                .unwrap();

        assert_eq!(output, "request failed: [REDACTED]");
        assert!(!output.contains("api-secret-test-value"));
    }

    #[test]
    fn masks_private_key_hex_material() {
        let input =
            "private_key=0x1111111111111111111111111111111111111111111111111111111111111111";

        let output = redact_and_validate_log_text(input, &[]).unwrap();

        assert_eq!(output, "private_key=[REDACTED]");
    }

    #[test]
    fn masks_poly_signature_header() {
        let input =
            "POLY_SIGNATURE: 0xaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

        let output = redact_and_validate_log_text(input, &[]).unwrap();

        assert_eq!(output, "POLY_SIGNATURE: [REDACTED]");
    }

    #[test]
    fn masks_bearer_token() {
        let input = "authorization failed for Bearer live-token-value";

        let output = redact_and_validate_log_text(input, &[]).unwrap();

        assert_eq!(output, "authorization failed for Bearer [REDACTED]");
    }

    #[test]
    fn masks_token_id_long_decimal_value() {
        let input =
            "token_id=71321045679252212594626385532706912750332728571942532289631379312455583992563 rejected";

        let output = redact_and_validate_log_text(input, &[]).unwrap();

        assert_eq!(output, "token_id=[REDACTED] rejected");
    }

    #[test]
    fn masks_uuid_api_key() {
        let input = "api_key=550e8400-e29b-41d4-a716-446655440000 unauthorized";

        let output = redact_and_validate_log_text(input, &[]).unwrap();

        assert_eq!(output, "api_key=[REDACTED] unauthorized");
    }

    #[test]
    fn validation_rejects_unredacted_known_value() {
        let sensitive = [SensitiveValue::new(
            SensitiveDataKind::ApiPassphrase,
            "passphrase-test-value".to_string(),
        )
        .unwrap()];

        assert_eq!(
            ensure_redacted_text_safe("passphrase-test-value", &sensitive),
            Err(LogRedactionError::SensitiveMaterialDetected {
                kind: SensitiveDataKind::ApiPassphrase,
            })
        );
    }

    #[test]
    fn validation_rejects_unredacted_labeled_value() {
        assert_eq!(
            ensure_redacted_text_safe("api_secret=still-visible", &[]),
            Err(LogRedactionError::SensitiveMaterialDetected {
                kind: SensitiveDataKind::Unknown,
            })
        );
    }

    #[test]
    fn rejects_empty_sensitive_value_contract() {
        assert_eq!(
            SensitiveValue::new(SensitiveDataKind::PrivateKey, " ".to_string()),
            Err(LogRedactionError::EmptySensitiveValue {
                kind: SensitiveDataKind::PrivateKey,
            })
        );
    }
}
