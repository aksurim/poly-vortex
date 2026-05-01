use crate::bot_state::BotState;
use core::fmt;

pub const MAX_ALLOWED_DRIFT_MS: u64 = 50;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimeSyncCheck {
    pub bot_id: String,
    pub local_timestamp_unix_ms: u64,
    pub ntp_timestamp_unix_ms: Option<u64>,
    pub polymarket_server_timestamp_unix_ms: Option<u64>,
    pub max_allowed_drift_ms: u64,
}

impl TimeSyncCheck {
    pub fn validate(&self) -> Result<TimeSyncStatus, TimeSyncError> {
        if self.bot_id.trim().is_empty() {
            return Err(TimeSyncError::MissingField {
                field: TimeSyncField::BotId,
            });
        }

        if self.local_timestamp_unix_ms == 0 {
            return Err(TimeSyncError::MissingField {
                field: TimeSyncField::LocalTimestamp,
            });
        }

        if self.max_allowed_drift_ms == 0 || self.max_allowed_drift_ms > MAX_ALLOWED_DRIFT_MS {
            return Err(TimeSyncError::InvalidDriftLimit {
                configured_ms: self.max_allowed_drift_ms,
                max_ms: MAX_ALLOWED_DRIFT_MS,
            });
        }

        let ntp_timestamp_unix_ms =
            self.ntp_timestamp_unix_ms
                .ok_or(TimeSyncError::NtpUnavailable {
                    action: TimeSyncFailureAction::MoveToLocked,
                })?;

        if ntp_timestamp_unix_ms == 0 {
            return Err(TimeSyncError::MissingField {
                field: TimeSyncField::NtpTimestamp,
            });
        }

        let ntp_drift_ms = absolute_diff_ms(self.local_timestamp_unix_ms, ntp_timestamp_unix_ms);
        if ntp_drift_ms > self.max_allowed_drift_ms {
            return Err(TimeSyncError::DriftExceeded {
                source: TimeReferenceSource::Ntp,
                observed_ms: ntp_drift_ms,
                max_ms: self.max_allowed_drift_ms,
                action: TimeSyncFailureAction::MoveToLocked,
            });
        }

        let polymarket_server_drift_ms = self
            .polymarket_server_timestamp_unix_ms
            .filter(|timestamp| *timestamp > 0)
            .map(|timestamp| absolute_diff_ms(self.local_timestamp_unix_ms, timestamp));

        if let Some(observed_ms) = polymarket_server_drift_ms {
            if observed_ms > self.max_allowed_drift_ms {
                return Err(TimeSyncError::DriftExceeded {
                    source: TimeReferenceSource::PolymarketServerTime,
                    observed_ms,
                    max_ms: self.max_allowed_drift_ms,
                    action: TimeSyncFailureAction::MoveToLocked,
                });
            }
        }

        Ok(TimeSyncStatus {
            bot_id: self.bot_id.clone(),
            ntp_drift_ms,
            polymarket_server_drift_ms,
            max_allowed_drift_ms: self.max_allowed_drift_ms,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimeSyncStatus {
    pub bot_id: String,
    pub ntp_drift_ms: u64,
    pub polymarket_server_drift_ms: Option<u64>,
    pub max_allowed_drift_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimeReferenceSource {
    Ntp,
    PolymarketServerTime,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimeSyncField {
    BotId,
    LocalTimestamp,
    NtpTimestamp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimeSyncFailureAction {
    MoveToLocked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimeSyncError {
    MissingField {
        field: TimeSyncField,
    },
    InvalidDriftLimit {
        configured_ms: u64,
        max_ms: u64,
    },
    NtpUnavailable {
        action: TimeSyncFailureAction,
    },
    DriftExceeded {
        source: TimeReferenceSource,
        observed_ms: u64,
        max_ms: u64,
        action: TimeSyncFailureAction,
    },
    CheckMissing,
}

impl TimeSyncError {
    pub const fn blocks_ready(&self) -> bool {
        true
    }

    pub const fn recommended_state(&self) -> BotState {
        BotState::Locked
    }
}

impl fmt::Display for TimeSyncError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingField { field } => {
                write!(formatter, "time sync field {field:?} is missing")
            }
            Self::InvalidDriftLimit {
                configured_ms,
                max_ms,
            } => {
                write!(
                    formatter,
                    "time sync drift limit {configured_ms}ms exceeds maximum {max_ms}ms"
                )
            }
            Self::NtpUnavailable { action } => {
                write!(
                    formatter,
                    "NTP reference is unavailable; required action: {action:?}"
                )
            }
            Self::DriftExceeded {
                source,
                observed_ms,
                max_ms,
                action,
            } => {
                write!(
                    formatter,
                    "time drift from {source:?} is {observed_ms}ms and exceeds {max_ms}ms; required action: {action:?}"
                )
            }
            Self::CheckMissing => formatter.write_str("time sync check is missing"),
        }
    }
}

impl core::error::Error for TimeSyncError {}

pub fn ensure_time_sync_allows_ready(
    check: Option<&TimeSyncCheck>,
) -> Result<TimeSyncStatus, TimeSyncError> {
    let check = check.ok_or(TimeSyncError::CheckMissing)?;
    check.validate()
}

fn absolute_diff_ms(left: u64, right: u64) -> u64 {
    left.abs_diff(right)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn valid_check() -> TimeSyncCheck {
        TimeSyncCheck {
            bot_id: "bot_btc_5m_001".to_string(),
            local_timestamp_unix_ms: 1_776_000_000_000,
            ntp_timestamp_unix_ms: Some(1_776_000_000_025),
            polymarket_server_timestamp_unix_ms: Some(1_776_000_000_030),
            max_allowed_drift_ms: MAX_ALLOWED_DRIFT_MS,
        }
    }

    #[test]
    fn accepts_synchronized_clock_before_ready() {
        let status = ensure_time_sync_allows_ready(Some(&valid_check())).unwrap();

        assert_eq!(status.bot_id, "bot_btc_5m_001");
        assert_eq!(status.ntp_drift_ms, 25);
        assert_eq!(status.polymarket_server_drift_ms, Some(30));
        assert_eq!(status.max_allowed_drift_ms, MAX_ALLOWED_DRIFT_MS);
    }

    #[test]
    fn rejects_missing_time_sync_check() {
        let error = ensure_time_sync_allows_ready(None).unwrap_err();

        assert_eq!(error, TimeSyncError::CheckMissing);
        assert!(error.blocks_ready());
        assert_eq!(error.recommended_state(), BotState::Locked);
    }

    #[test]
    fn rejects_missing_bot_id() {
        let mut check = valid_check();
        check.bot_id = " ".to_string();

        assert_eq!(
            ensure_time_sync_allows_ready(Some(&check)),
            Err(TimeSyncError::MissingField {
                field: TimeSyncField::BotId,
            })
        );
    }

    #[test]
    fn rejects_missing_local_timestamp() {
        let mut check = valid_check();
        check.local_timestamp_unix_ms = 0;

        assert_eq!(
            ensure_time_sync_allows_ready(Some(&check)),
            Err(TimeSyncError::MissingField {
                field: TimeSyncField::LocalTimestamp,
            })
        );
    }

    #[test]
    fn rejects_missing_ntp_reference() {
        let mut check = valid_check();
        check.ntp_timestamp_unix_ms = None;

        assert_eq!(
            ensure_time_sync_allows_ready(Some(&check)),
            Err(TimeSyncError::NtpUnavailable {
                action: TimeSyncFailureAction::MoveToLocked,
            })
        );
    }

    #[test]
    fn rejects_zero_ntp_timestamp() {
        let mut check = valid_check();
        check.ntp_timestamp_unix_ms = Some(0);

        assert_eq!(
            ensure_time_sync_allows_ready(Some(&check)),
            Err(TimeSyncError::MissingField {
                field: TimeSyncField::NtpTimestamp,
            })
        );
    }

    #[test]
    fn rejects_invalid_drift_limit_above_blueprint_maximum() {
        let mut check = valid_check();
        check.max_allowed_drift_ms = 51;

        assert_eq!(
            ensure_time_sync_allows_ready(Some(&check)),
            Err(TimeSyncError::InvalidDriftLimit {
                configured_ms: 51,
                max_ms: MAX_ALLOWED_DRIFT_MS,
            })
        );
    }

    #[test]
    fn rejects_high_ntp_drift() {
        let mut check = valid_check();
        check.ntp_timestamp_unix_ms = Some(1_776_000_000_051);

        assert_eq!(
            ensure_time_sync_allows_ready(Some(&check)),
            Err(TimeSyncError::DriftExceeded {
                source: TimeReferenceSource::Ntp,
                observed_ms: 51,
                max_ms: MAX_ALLOWED_DRIFT_MS,
                action: TimeSyncFailureAction::MoveToLocked,
            })
        );
    }

    #[test]
    fn rejects_high_polymarket_server_time_drift_when_present() {
        let mut check = valid_check();
        check.polymarket_server_timestamp_unix_ms = Some(1_775_999_999_949);

        assert_eq!(
            ensure_time_sync_allows_ready(Some(&check)),
            Err(TimeSyncError::DriftExceeded {
                source: TimeReferenceSource::PolymarketServerTime,
                observed_ms: 51,
                max_ms: MAX_ALLOWED_DRIFT_MS,
                action: TimeSyncFailureAction::MoveToLocked,
            })
        );
    }

    #[test]
    fn accepts_without_polymarket_server_time_but_requires_ntp() {
        let mut check = valid_check();
        check.polymarket_server_timestamp_unix_ms = None;

        let status = ensure_time_sync_allows_ready(Some(&check)).unwrap();

        assert_eq!(status.ntp_drift_ms, 25);
        assert_eq!(status.polymarket_server_drift_ms, None);
    }
}
