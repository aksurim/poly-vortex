use crate::operational_mode::OperationalMode;
use core::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OrderAuditStage {
    Decision,
    DryRunOrder,
    RealOrder,
    Response,
    Validation,
    Fill,
    Cancellation,
    Error,
    Latency,
}

impl OrderAuditStage {
    pub const DECISION: &'static str = "DECISION";
    pub const DRY_RUN_ORDER: &'static str = "DRY_RUN_ORDER";
    pub const REAL_ORDER: &'static str = "REAL_ORDER";
    pub const RESPONSE: &'static str = "RESPONSE";
    pub const VALIDATION: &'static str = "VALIDATION";
    pub const FILL: &'static str = "FILL";
    pub const CANCELLATION: &'static str = "CANCELLATION";
    pub const ERROR: &'static str = "ERROR";
    pub const LATENCY: &'static str = "LATENCY";

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Decision => Self::DECISION,
            Self::DryRunOrder => Self::DRY_RUN_ORDER,
            Self::RealOrder => Self::REAL_ORDER,
            Self::Response => Self::RESPONSE,
            Self::Validation => Self::VALIDATION,
            Self::Fill => Self::FILL,
            Self::Cancellation => Self::CANCELLATION,
            Self::Error => Self::ERROR,
            Self::Latency => Self::LATENCY,
        }
    }
}

impl fmt::Display for OrderAuditStage {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrderAuditTrail {
    pub events: Vec<OrderAuditEvent>,
}

impl OrderAuditTrail {
    pub fn validate(&self) -> Result<(), OrderAuditError> {
        if self.events.is_empty() {
            return Err(OrderAuditError::TrailEmpty);
        }

        let first = self.events.first().ok_or(OrderAuditError::TrailEmpty)?;

        for event in &self.events {
            event.validate()?;

            if event.bot_id != first.bot_id {
                return Err(OrderAuditError::InconsistentCorrelation {
                    field: OrderAuditField::BotId,
                });
            }

            if event.market_id != first.market_id {
                return Err(OrderAuditError::InconsistentCorrelation {
                    field: OrderAuditField::MarketId,
                });
            }

            if event.correlation_id != first.correlation_id {
                return Err(OrderAuditError::InconsistentCorrelation {
                    field: OrderAuditField::CorrelationId,
                });
            }
        }

        self.require_stage(OrderAuditStage::Decision)?;
        self.require_stage(OrderAuditStage::DryRunOrder)?;
        self.require_stage(OrderAuditStage::Latency)?;

        if !self.has_terminal_evidence() {
            return Err(OrderAuditError::TerminalEvidenceMissing);
        }

        Ok(())
    }

    fn require_stage(&self, stage: OrderAuditStage) -> Result<(), OrderAuditError> {
        if self.events.iter().any(|event| event.stage == stage) {
            Ok(())
        } else {
            Err(OrderAuditError::StageMissing { stage })
        }
    }

    fn has_terminal_evidence(&self) -> bool {
        self.events.iter().any(|event| match event.stage {
            OrderAuditStage::Validation
            | OrderAuditStage::Fill
            | OrderAuditStage::Cancellation
            | OrderAuditStage::Error => true,
            OrderAuditStage::Response => event
                .response
                .as_ref()
                .is_some_and(|response| !response.success),
            _ => false,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrderAuditEvent {
    pub stage: OrderAuditStage,
    pub bot_id: String,
    pub market_id: String,
    pub correlation_id: String,
    pub order_id: Option<String>,
    pub timestamp_unix_ms: u64,
    pub operational_mode: OperationalMode,
    pub real_order_permitted: bool,
    pub heartbeat_blocker_resolved: bool,
    pub decision: Option<OrderAuditDecision>,
    pub dry_run_order: Option<OrderAuditOrderSnapshot>,
    pub real_order: Option<OrderAuditOrderSnapshot>,
    pub response: Option<OrderAuditResponse>,
    pub validation: Option<OrderAuditValidation>,
    pub fill: Option<OrderAuditFill>,
    pub cancellation: Option<OrderAuditCancellation>,
    pub error: Option<OrderAuditErrorDetail>,
    pub latency: Option<OrderAuditLatencySnapshot>,
}

impl OrderAuditEvent {
    pub fn validate(&self) -> Result<(), OrderAuditError> {
        self.validate_common_fields()?;

        match self.stage {
            OrderAuditStage::Decision => require_payload(self.decision.is_some(), self.stage),
            OrderAuditStage::DryRunOrder => {
                require_payload(self.dry_run_order.is_some(), self.stage)
            }
            OrderAuditStage::RealOrder => {
                require_payload(self.real_order.is_some(), self.stage)?;
                self.validate_real_order_permission()
            }
            OrderAuditStage::Response => require_payload(self.response.is_some(), self.stage),
            OrderAuditStage::Validation => require_payload(self.validation.is_some(), self.stage),
            OrderAuditStage::Fill => require_payload(self.fill.is_some(), self.stage),
            OrderAuditStage::Cancellation => {
                require_payload(self.cancellation.is_some(), self.stage)
            }
            OrderAuditStage::Error => require_payload(self.error.is_some(), self.stage),
            OrderAuditStage::Latency => require_payload(self.latency.is_some(), self.stage),
        }
    }

    fn validate_common_fields(&self) -> Result<(), OrderAuditError> {
        if self.bot_id.trim().is_empty() {
            return Err(OrderAuditError::MissingField {
                field: OrderAuditField::BotId,
            });
        }

        if self.market_id.trim().is_empty() {
            return Err(OrderAuditError::MissingField {
                field: OrderAuditField::MarketId,
            });
        }

        if self.correlation_id.trim().is_empty() {
            return Err(OrderAuditError::MissingField {
                field: OrderAuditField::CorrelationId,
            });
        }

        if self.timestamp_unix_ms == 0 {
            return Err(OrderAuditError::MissingField {
                field: OrderAuditField::Timestamp,
            });
        }

        if matches!(
            self.stage,
            OrderAuditStage::Response
                | OrderAuditStage::Validation
                | OrderAuditStage::Fill
                | OrderAuditStage::Cancellation
        ) && self
            .order_id
            .as_ref()
            .is_none_or(|order_id| order_id.trim().is_empty())
        {
            return Err(OrderAuditError::MissingField {
                field: OrderAuditField::OrderId,
            });
        }

        Ok(())
    }

    fn validate_real_order_permission(&self) -> Result<(), OrderAuditError> {
        if self.operational_mode != OperationalMode::LiveTrading {
            return Err(OrderAuditError::RealOrderAuditBlocked);
        }

        if !self.real_order_permitted {
            return Err(OrderAuditError::RealOrderAuditBlocked);
        }

        if !self.heartbeat_blocker_resolved {
            return Err(OrderAuditError::HeartbeatBlockerActive);
        }

        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OrderAuditDecision {
    pub signal_accepted: bool,
    pub risk_accepted: bool,
    pub latency_accepted: bool,
    pub flags_accepted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrderAuditOrderSnapshot {
    pub side: OrderAuditSide,
    pub order_type: OrderAuditOrderType,
    pub post_only: bool,
    pub token_id: String,
    pub price_scaled: u64,
    pub size_scaled: u64,
    pub fee_rate_bps: u16,
    pub tick_size_scaled: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrderAuditSide {
    Buy,
    Sell,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrderAuditOrderType {
    Gtc,
    Gtd,
    Fok,
    Fak,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OrderAuditResponse {
    pub success: bool,
    pub status: OrderAuditResponseStatus,
    pub error_present: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrderAuditResponseStatus {
    Live,
    Matched,
    Delayed,
    Unmatched,
    Rejected,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OrderAuditValidation {
    pub api_rechecked: bool,
    pub open_orders_rechecked: bool,
    pub fills_rechecked: bool,
    pub position_rechecked: bool,
    pub fill_state: OrderAuditFillState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OrderAuditFill {
    pub state: OrderAuditFillState,
    pub filled_size_scaled: u64,
    pub remaining_size_scaled: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrderAuditFillState {
    NoFill,
    Partial,
    Full,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OrderAuditCancellation {
    pub requested: bool,
    pub confirmed: bool,
    pub not_canceled_count: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OrderAuditErrorDetail {
    pub kind: OrderAuditFailureKind,
    pub retryable: bool,
    pub moved_to_safe_state: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrderAuditFailureKind {
    Network,
    Rejected,
    Timeout,
    RateLimit,
    ExchangeUnavailable,
    Persistence,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OrderAuditLatencySnapshot {
    pub decision_latency_ms: u64,
    pub dry_run_latency_ms: u64,
    pub submit_latency_ms: Option<u64>,
    pub validation_latency_ms: u64,
    pub total_latency_ms: u64,
}

impl OrderAuditLatencySnapshot {
    pub const fn validate(&self) -> Result<(), OrderAuditError> {
        if self.total_latency_ms == 0 {
            return Err(OrderAuditError::InvalidLatency);
        }

        if self.decision_latency_ms > self.total_latency_ms
            || self.dry_run_latency_ms > self.total_latency_ms
            || self.validation_latency_ms > self.total_latency_ms
        {
            return Err(OrderAuditError::InvalidLatency);
        }

        if let Some(submit_latency_ms) = self.submit_latency_ms {
            if submit_latency_ms > self.total_latency_ms {
                return Err(OrderAuditError::InvalidLatency);
            }
        }

        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrderAuditPersistenceOutcome {
    Committed,
    RolledBackAndRecorded,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrderAuditField {
    BotId,
    MarketId,
    CorrelationId,
    OrderId,
    Timestamp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrderAuditError {
    TrailEmpty,
    StageMissing { stage: OrderAuditStage },
    StagePayloadMissing { stage: OrderAuditStage },
    MissingField { field: OrderAuditField },
    InconsistentCorrelation { field: OrderAuditField },
    TerminalEvidenceMissing,
    RealOrderAuditBlocked,
    HeartbeatBlockerActive,
    InvalidLatency,
    PersistenceFailedRecorded,
}

impl OrderAuditError {
    pub const fn blocks_order_progress(&self) -> bool {
        true
    }
}

impl fmt::Display for OrderAuditError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TrailEmpty => formatter.write_str("order audit trail is empty"),
            Self::StageMissing { stage } => {
                write!(formatter, "order audit stage {stage} is missing")
            }
            Self::StagePayloadMissing { stage } => {
                write!(formatter, "order audit stage {stage} is missing payload")
            }
            Self::MissingField { field } => {
                write!(formatter, "order audit field {field:?} is missing")
            }
            Self::InconsistentCorrelation { field } => {
                write!(formatter, "order audit field {field:?} is inconsistent")
            }
            Self::TerminalEvidenceMissing => {
                formatter.write_str("order audit trail has no terminal evidence")
            }
            Self::RealOrderAuditBlocked => {
                formatter.write_str("real order audit is blocked by operational gates")
            }
            Self::HeartbeatBlockerActive => {
                formatter.write_str("BLOCKER-001 blocks real order audit")
            }
            Self::InvalidLatency => formatter.write_str("order audit latency snapshot is invalid"),
            Self::PersistenceFailedRecorded => {
                formatter.write_str("order audit persistence failed and was recorded")
            }
        }
    }
}

impl core::error::Error for OrderAuditError {}

pub fn validate_order_audit_trail(trail: &OrderAuditTrail) -> Result<(), OrderAuditError> {
    trail.validate()
}

pub fn simulate_order_audit_persistence(
    trail: &OrderAuditTrail,
    simulated_persistence_failure: bool,
) -> Result<OrderAuditPersistenceOutcome, OrderAuditError> {
    trail.validate()?;

    if simulated_persistence_failure {
        return Err(OrderAuditError::PersistenceFailedRecorded);
    }

    Ok(OrderAuditPersistenceOutcome::Committed)
}

fn require_payload(has_payload: bool, stage: OrderAuditStage) -> Result<(), OrderAuditError> {
    if has_payload {
        Ok(())
    } else {
        Err(OrderAuditError::StagePayloadMissing { stage })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn order_snapshot() -> OrderAuditOrderSnapshot {
        OrderAuditOrderSnapshot {
            side: OrderAuditSide::Buy,
            order_type: OrderAuditOrderType::Gtc,
            post_only: true,
            token_id: "token_123".to_string(),
            price_scaled: 500_000,
            size_scaled: 10_000_000,
            fee_rate_bps: 0,
            tick_size_scaled: 10_000,
        }
    }

    fn base_event(stage: OrderAuditStage) -> OrderAuditEvent {
        OrderAuditEvent {
            stage,
            bot_id: "bot_btc_5m_001".to_string(),
            market_id: "condition_123".to_string(),
            correlation_id: "corr_001".to_string(),
            order_id: None,
            timestamp_unix_ms: 1_776_000_000_000,
            operational_mode: OperationalMode::PaperTrading,
            real_order_permitted: false,
            heartbeat_blocker_resolved: false,
            decision: None,
            dry_run_order: None,
            real_order: None,
            response: None,
            validation: None,
            fill: None,
            cancellation: None,
            error: None,
            latency: None,
        }
    }

    fn decision_event() -> OrderAuditEvent {
        OrderAuditEvent {
            decision: Some(OrderAuditDecision {
                signal_accepted: true,
                risk_accepted: true,
                latency_accepted: true,
                flags_accepted: true,
            }),
            ..base_event(OrderAuditStage::Decision)
        }
    }

    fn dry_run_event() -> OrderAuditEvent {
        OrderAuditEvent {
            dry_run_order: Some(order_snapshot()),
            ..base_event(OrderAuditStage::DryRunOrder)
        }
    }

    fn latency_event() -> OrderAuditEvent {
        OrderAuditEvent {
            latency: Some(OrderAuditLatencySnapshot {
                decision_latency_ms: 3,
                dry_run_latency_ms: 4,
                submit_latency_ms: None,
                validation_latency_ms: 5,
                total_latency_ms: 12,
            }),
            ..base_event(OrderAuditStage::Latency)
        }
    }

    fn response_event(success: bool, status: OrderAuditResponseStatus) -> OrderAuditEvent {
        OrderAuditEvent {
            order_id: Some("0xorder".to_string()),
            response: Some(OrderAuditResponse {
                success,
                status,
                error_present: !success,
            }),
            ..base_event(OrderAuditStage::Response)
        }
    }

    fn validation_event(fill_state: OrderAuditFillState) -> OrderAuditEvent {
        OrderAuditEvent {
            order_id: Some("0xorder".to_string()),
            validation: Some(OrderAuditValidation {
                api_rechecked: true,
                open_orders_rechecked: true,
                fills_rechecked: true,
                position_rechecked: true,
                fill_state,
            }),
            ..base_event(OrderAuditStage::Validation)
        }
    }

    fn minimum_trail_with(terminal: OrderAuditEvent) -> OrderAuditTrail {
        OrderAuditTrail {
            events: vec![decision_event(), dry_run_event(), latency_event(), terminal],
        }
    }

    #[test]
    fn accepts_order_without_fill_after_validation() {
        let trail = minimum_trail_with(validation_event(OrderAuditFillState::NoFill));

        assert_eq!(validate_order_audit_trail(&trail), Ok(()));
        assert_eq!(
            simulate_order_audit_persistence(&trail, false),
            Ok(OrderAuditPersistenceOutcome::Committed)
        );
    }

    #[test]
    fn accepts_partial_fill_audit_trail() {
        let mut trail = minimum_trail_with(validation_event(OrderAuditFillState::Partial));
        trail.events.push(OrderAuditEvent {
            order_id: Some("0xorder".to_string()),
            fill: Some(OrderAuditFill {
                state: OrderAuditFillState::Partial,
                filled_size_scaled: 4_000_000,
                remaining_size_scaled: 6_000_000,
            }),
            ..base_event(OrderAuditStage::Fill)
        });

        assert_eq!(trail.validate(), Ok(()));
    }

    #[test]
    fn accepts_canceled_order_audit_trail() {
        let trail = minimum_trail_with(OrderAuditEvent {
            order_id: Some("0xorder".to_string()),
            cancellation: Some(OrderAuditCancellation {
                requested: true,
                confirmed: true,
                not_canceled_count: 0,
            }),
            ..base_event(OrderAuditStage::Cancellation)
        });

        assert_eq!(trail.validate(), Ok(()));
    }

    #[test]
    fn accepts_rejected_order_response_audit_trail() {
        let trail = minimum_trail_with(response_event(false, OrderAuditResponseStatus::Rejected));

        assert_eq!(trail.validate(), Ok(()));
    }

    #[test]
    fn accepts_network_error_audit_trail() {
        let trail = minimum_trail_with(OrderAuditEvent {
            error: Some(OrderAuditErrorDetail {
                kind: OrderAuditFailureKind::Network,
                retryable: true,
                moved_to_safe_state: true,
            }),
            ..base_event(OrderAuditStage::Error)
        });

        assert_eq!(trail.validate(), Ok(()));
    }

    #[test]
    fn records_and_blocks_on_persistence_failure() {
        let trail = minimum_trail_with(validation_event(OrderAuditFillState::NoFill));
        let error = simulate_order_audit_persistence(&trail, true).unwrap_err();

        assert_eq!(error, OrderAuditError::PersistenceFailedRecorded);
        assert!(error.blocks_order_progress());
    }

    #[test]
    fn rejects_trail_without_required_stage() {
        let trail = OrderAuditTrail {
            events: vec![
                decision_event(),
                validation_event(OrderAuditFillState::NoFill),
            ],
        };

        assert_eq!(
            trail.validate(),
            Err(OrderAuditError::StageMissing {
                stage: OrderAuditStage::DryRunOrder,
            })
        );
    }

    #[test]
    fn rejects_real_order_audit_while_heartbeat_blocker_is_active() {
        let event = OrderAuditEvent {
            operational_mode: OperationalMode::LiveTrading,
            real_order_permitted: true,
            heartbeat_blocker_resolved: false,
            real_order: Some(order_snapshot()),
            ..base_event(OrderAuditStage::RealOrder)
        };

        assert_eq!(
            event.validate(),
            Err(OrderAuditError::HeartbeatBlockerActive)
        );
    }

    #[test]
    fn rejects_inconsistent_correlation() {
        let mut terminal = validation_event(OrderAuditFillState::NoFill);
        terminal.correlation_id = "other_corr".to_string();
        let trail = minimum_trail_with(terminal);

        assert_eq!(
            trail.validate(),
            Err(OrderAuditError::InconsistentCorrelation {
                field: OrderAuditField::CorrelationId,
            })
        );
    }

    #[test]
    fn renders_canonical_stage_names() {
        let cases = [
            (OrderAuditStage::Decision, "DECISION"),
            (OrderAuditStage::DryRunOrder, "DRY_RUN_ORDER"),
            (OrderAuditStage::RealOrder, "REAL_ORDER"),
            (OrderAuditStage::Response, "RESPONSE"),
            (OrderAuditStage::Validation, "VALIDATION"),
            (OrderAuditStage::Fill, "FILL"),
            (OrderAuditStage::Cancellation, "CANCELLATION"),
            (OrderAuditStage::Error, "ERROR"),
            (OrderAuditStage::Latency, "LATENCY"),
        ];

        for (stage, canonical) in cases {
            assert_eq!(stage.as_str(), canonical);
            assert_eq!(stage.to_string(), canonical);
        }
    }
}
