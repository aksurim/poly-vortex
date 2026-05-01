use crate::bot_event::BotEventKind;
use crate::bot_state::BotState;
use crate::feature_flags::FeatureFlags;
use crate::operational_mode::OperationalMode;
use core::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AuditLogEventKind {
    EntryDecision,
    Rejection,
    DryRun,
    Timeout,
    Cancellation,
    PartialFill,
    Error,
}

impl AuditLogEventKind {
    pub const ENTRY_DECISION: &'static str = "ENTRY_DECISION";
    pub const REJECTION: &'static str = "REJECTION";
    pub const DRY_RUN: &'static str = "DRY_RUN";
    pub const TIMEOUT: &'static str = "TIMEOUT";
    pub const CANCELLATION: &'static str = "CANCELLATION";
    pub const PARTIAL_FILL: &'static str = "PARTIAL_FILL";
    pub const ERROR: &'static str = "ERROR";

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::EntryDecision => Self::ENTRY_DECISION,
            Self::Rejection => Self::REJECTION,
            Self::DryRun => Self::DRY_RUN,
            Self::Timeout => Self::TIMEOUT,
            Self::Cancellation => Self::CANCELLATION,
            Self::PartialFill => Self::PARTIAL_FILL,
            Self::Error => Self::ERROR,
        }
    }
}

impl fmt::Display for AuditLogEventKind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditLogRecord {
    pub kind: AuditLogEventKind,
    pub context: AuditLogContext,
    pub detail: AuditLogDetail,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditLogContext {
    pub bot_id: String,
    pub market_id: String,
    pub timestamp_unix_ms: u64,
    pub operational_mode: OperationalMode,
    pub feature_flags: FeatureFlags,
    pub bot_state: BotState,
    pub ofi_scaled: i64,
    pub delta_scaled: i64,
    pub latency_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditLogDetail {
    pub reason_code: AuditReasonCode,
    pub related_event: Option<BotEventKind>,
}

impl AuditLogRecord {
    pub fn validate(&self) -> Result<(), AuditLogError> {
        self.context.validate()?;
        self.detail.validate()
    }

    pub fn is_valid_pre_execution_log(&self, action: CriticalLoggedAction) -> bool {
        self.validate().is_ok() && action.is_covered_by(self.kind)
    }
}

impl AuditLogContext {
    pub fn validate(&self) -> Result<(), AuditLogError> {
        if self.bot_id.trim().is_empty() {
            return Err(AuditLogError::MissingField {
                field: AuditLogField::BotId,
            });
        }

        if self.market_id.trim().is_empty() {
            return Err(AuditLogError::MissingField {
                field: AuditLogField::MarketId,
            });
        }

        if self.timestamp_unix_ms == 0 {
            return Err(AuditLogError::MissingField {
                field: AuditLogField::Timestamp,
            });
        }

        Ok(())
    }
}

impl AuditLogDetail {
    pub const fn validate(&self) -> Result<(), AuditLogError> {
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuditReasonCode {
    EntrySignalEvaluated,
    RejectedByState,
    RejectedByRisk,
    RejectedByFlags,
    RejectedByLatency,
    DryRunStarted,
    DryRunRejected,
    DryRunApproved,
    TimeoutObserved,
    CancellationRequested,
    PartialFillObserved,
    ErrorObserved,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CriticalLoggedAction {
    EvaluateEntry,
    StartDryRun,
    SubmitOrder,
    HandleTimeout,
    CancelOrder,
    RecordPartialFill,
    RecordError,
}

impl CriticalLoggedAction {
    pub const fn is_covered_by(self, kind: AuditLogEventKind) -> bool {
        matches!(
            (self, kind),
            (Self::EvaluateEntry, AuditLogEventKind::EntryDecision)
                | (Self::EvaluateEntry, AuditLogEventKind::Rejection)
                | (Self::StartDryRun, AuditLogEventKind::DryRun)
                | (Self::SubmitOrder, AuditLogEventKind::DryRun)
                | (Self::HandleTimeout, AuditLogEventKind::Timeout)
                | (Self::CancelOrder, AuditLogEventKind::Cancellation)
                | (Self::RecordPartialFill, AuditLogEventKind::PartialFill)
                | (Self::RecordError, AuditLogEventKind::Error)
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuditLogField {
    BotId,
    MarketId,
    Timestamp,
    OperationalMode,
    FeatureFlags,
    Ofi,
    Delta,
    Latency,
    BotState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuditLogError {
    MissingField { field: AuditLogField },
    PreExecutionLogMissing { action: CriticalLoggedAction },
    PreExecutionLogInvalid { action: CriticalLoggedAction },
}

impl AuditLogError {
    pub const fn blocks_critical_action(&self) -> bool {
        true
    }
}

impl fmt::Display for AuditLogError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingField { field } => {
                write!(formatter, "audit log field {field:?} is missing")
            }
            Self::PreExecutionLogMissing { action } => {
                write!(
                    formatter,
                    "pre-execution audit log is missing for action {action:?}"
                )
            }
            Self::PreExecutionLogInvalid { action } => {
                write!(
                    formatter,
                    "pre-execution audit log is invalid for action {action:?}"
                )
            }
        }
    }
}

impl core::error::Error for AuditLogError {}

pub fn ensure_pre_execution_log_present(
    action: CriticalLoggedAction,
    record: Option<&AuditLogRecord>,
) -> Result<(), AuditLogError> {
    let record = record.ok_or(AuditLogError::PreExecutionLogMissing { action })?;

    if !record.is_valid_pre_execution_log(action) {
        return Err(AuditLogError::PreExecutionLogInvalid { action });
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn valid_context() -> AuditLogContext {
        AuditLogContext {
            bot_id: "bot_btc_5m_001".to_string(),
            market_id: "condition_123".to_string(),
            timestamp_unix_ms: 1_776_000_000_000,
            operational_mode: OperationalMode::Simulation,
            feature_flags: FeatureFlags::DEFAULT_SAFE,
            bot_state: BotState::Monitoring,
            ofi_scaled: 125,
            delta_scaled: 42,
            latency_ms: 12,
        }
    }

    fn record(kind: AuditLogEventKind, reason_code: AuditReasonCode) -> AuditLogRecord {
        AuditLogRecord {
            kind,
            context: valid_context(),
            detail: AuditLogDetail {
                reason_code,
                related_event: Some(BotEventKind::SignalGenerated),
            },
        }
    }

    #[test]
    fn accepts_required_entry_decision_log_fields() {
        let log = record(
            AuditLogEventKind::EntryDecision,
            AuditReasonCode::EntrySignalEvaluated,
        );

        assert_eq!(log.validate(), Ok(()));
        assert_eq!(
            ensure_pre_execution_log_present(CriticalLoggedAction::EvaluateEntry, Some(&log)),
            Ok(())
        );
    }

    #[test]
    fn rejects_execution_when_log_is_missing() {
        let error =
            ensure_pre_execution_log_present(CriticalLoggedAction::SubmitOrder, None).unwrap_err();

        assert_eq!(
            error,
            AuditLogError::PreExecutionLogMissing {
                action: CriticalLoggedAction::SubmitOrder,
            }
        );
        assert!(error.blocks_critical_action());
    }

    #[test]
    fn rejects_execution_when_log_kind_does_not_cover_action() {
        let log = record(
            AuditLogEventKind::EntryDecision,
            AuditReasonCode::EntrySignalEvaluated,
        );

        assert_eq!(
            ensure_pre_execution_log_present(CriticalLoggedAction::CancelOrder, Some(&log)),
            Err(AuditLogError::PreExecutionLogInvalid {
                action: CriticalLoggedAction::CancelOrder,
            })
        );
    }

    #[test]
    fn rejects_missing_bot_id() {
        let mut log = record(
            AuditLogEventKind::EntryDecision,
            AuditReasonCode::EntrySignalEvaluated,
        );
        log.context.bot_id = String::new();

        assert_eq!(
            log.validate(),
            Err(AuditLogError::MissingField {
                field: AuditLogField::BotId,
            })
        );
    }

    #[test]
    fn rejects_missing_market_id() {
        let mut log = record(
            AuditLogEventKind::EntryDecision,
            AuditReasonCode::EntrySignalEvaluated,
        );
        log.context.market_id = "  ".to_string();

        assert_eq!(
            log.validate(),
            Err(AuditLogError::MissingField {
                field: AuditLogField::MarketId,
            })
        );
    }

    #[test]
    fn rejects_missing_timestamp() {
        let mut log = record(
            AuditLogEventKind::EntryDecision,
            AuditReasonCode::EntrySignalEvaluated,
        );
        log.context.timestamp_unix_ms = 0;

        assert_eq!(
            log.validate(),
            Err(AuditLogError::MissingField {
                field: AuditLogField::Timestamp,
            })
        );
    }

    #[test]
    fn dry_run_log_covers_submit_order_gate() {
        let log = record(AuditLogEventKind::DryRun, AuditReasonCode::DryRunApproved);

        assert_eq!(
            ensure_pre_execution_log_present(CriticalLoggedAction::SubmitOrder, Some(&log)),
            Ok(())
        );
    }

    #[test]
    fn required_log_event_kinds_render_canonical_names() {
        let cases = [
            (AuditLogEventKind::EntryDecision, "ENTRY_DECISION"),
            (AuditLogEventKind::Rejection, "REJECTION"),
            (AuditLogEventKind::DryRun, "DRY_RUN"),
            (AuditLogEventKind::Timeout, "TIMEOUT"),
            (AuditLogEventKind::Cancellation, "CANCELLATION"),
            (AuditLogEventKind::PartialFill, "PARTIAL_FILL"),
            (AuditLogEventKind::Error, "ERROR"),
        ];

        for (kind, canonical) in cases {
            assert_eq!(kind.as_str(), canonical);
            assert_eq!(kind.to_string(), canonical);
        }
    }
}
