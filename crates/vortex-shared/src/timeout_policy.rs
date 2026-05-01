use crate::bot_state::BotState;
use core::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TimeoutOperation {
    ApiCall,
    OrderSubmission,
    Cancellation,
    Reconciliation,
    WebSocketHeartbeat,
}

impl TimeoutOperation {
    pub const API_CALL: &'static str = "API_CALL";
    pub const ORDER_SUBMISSION: &'static str = "ORDER_SUBMISSION";
    pub const CANCELLATION: &'static str = "CANCELLATION";
    pub const RECONCILIATION: &'static str = "RECONCILIATION";
    pub const WEB_SOCKET_HEARTBEAT: &'static str = "WEB_SOCKET_HEARTBEAT";

    pub const REQUIRED: [Self; 5] = [
        Self::ApiCall,
        Self::OrderSubmission,
        Self::Cancellation,
        Self::Reconciliation,
        Self::WebSocketHeartbeat,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ApiCall => Self::API_CALL,
            Self::OrderSubmission => Self::ORDER_SUBMISSION,
            Self::Cancellation => Self::CANCELLATION,
            Self::Reconciliation => Self::RECONCILIATION,
            Self::WebSocketHeartbeat => Self::WEB_SOCKET_HEARTBEAT,
        }
    }
}

impl fmt::Display for TimeoutOperation {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimeoutRecoveryAction {
    AbortOperation,
    RetryLimited,
    RevalidateState,
    MoveToLocked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeoutRule {
    pub operation: TimeoutOperation,
    pub timeout_ms: u64,
    pub max_retries: u8,
    pub recovery_action: TimeoutRecoveryAction,
}

impl TimeoutRule {
    pub const fn validate(&self) -> Result<(), TimeoutPolicyError> {
        if self.timeout_ms == 0 {
            return Err(TimeoutPolicyError::InvalidTimeout {
                operation: self.operation,
            });
        }

        if matches!(
            self.recovery_action,
            TimeoutRecoveryAction::AbortOperation
                | TimeoutRecoveryAction::RevalidateState
                | TimeoutRecoveryAction::MoveToLocked
        ) && self.max_retries > 0
        {
            return Err(TimeoutPolicyError::RetryNotAllowed {
                operation: self.operation,
            });
        }

        if matches!(self.recovery_action, TimeoutRecoveryAction::RetryLimited)
            && self.max_retries == 0
        {
            return Err(TimeoutPolicyError::RetryLimitMissing {
                operation: self.operation,
            });
        }

        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimeoutPolicy {
    pub bot_id: String,
    pub rules: Vec<TimeoutRule>,
}

impl TimeoutPolicy {
    pub fn validate(&self) -> Result<(), TimeoutPolicyError> {
        if self.bot_id.trim().is_empty() {
            return Err(TimeoutPolicyError::MissingField {
                field: TimeoutPolicyField::BotId,
            });
        }

        for rule in &self.rules {
            rule.validate()?;
        }

        for operation in TimeoutOperation::REQUIRED {
            if self.rule_for(operation).is_none() {
                return Err(TimeoutPolicyError::RequiredRuleMissing { operation });
            }
        }

        Ok(())
    }

    pub fn rule_for(&self, operation: TimeoutOperation) -> Option<&TimeoutRule> {
        self.rules.iter().find(|rule| rule.operation == operation)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimedOperationObservation {
    pub operation: TimeoutOperation,
    pub elapsed_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeoutDecision {
    pub operation: TimeoutOperation,
    pub elapsed_ms: u64,
    pub timeout_ms: u64,
    pub recovery_action: TimeoutRecoveryAction,
    pub next_state: BotState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimeoutPolicyField {
    BotId,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimeoutPolicyError {
    MissingField { field: TimeoutPolicyField },
    RequiredRuleMissing { operation: TimeoutOperation },
    InvalidTimeout { operation: TimeoutOperation },
    RetryNotAllowed { operation: TimeoutOperation },
    RetryLimitMissing { operation: TimeoutOperation },
    PolicyMissing,
    OperationTimedOut { decision: TimeoutDecision },
}

impl TimeoutPolicyError {
    pub const fn controlled_failure_state(&self) -> BotState {
        match self {
            Self::OperationTimedOut { decision } => decision.next_state,
            _ => BotState::Locked,
        }
    }
}

impl fmt::Display for TimeoutPolicyError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingField { field } => {
                write!(formatter, "timeout policy field {field:?} is missing")
            }
            Self::RequiredRuleMissing { operation } => {
                write!(formatter, "timeout rule for {operation} is missing")
            }
            Self::InvalidTimeout { operation } => {
                write!(formatter, "timeout for {operation} is invalid")
            }
            Self::RetryNotAllowed { operation } => {
                write!(formatter, "retry is not allowed for {operation}")
            }
            Self::RetryLimitMissing { operation } => {
                write!(formatter, "retry limit for {operation} is missing")
            }
            Self::PolicyMissing => formatter.write_str("timeout policy is missing"),
            Self::OperationTimedOut { decision } => {
                write!(
                    formatter,
                    "{operation} timed out after {elapsed_ms}ms; timeout={timeout_ms}ms; action={action:?}",
                    operation = decision.operation,
                    elapsed_ms = decision.elapsed_ms,
                    timeout_ms = decision.timeout_ms,
                    action = decision.recovery_action
                )
            }
        }
    }
}

impl core::error::Error for TimeoutPolicyError {}

pub fn ensure_operation_within_timeout(
    policy: Option<&TimeoutPolicy>,
    observation: TimedOperationObservation,
) -> Result<(), TimeoutPolicyError> {
    let policy = policy.ok_or(TimeoutPolicyError::PolicyMissing)?;
    policy.validate()?;
    let rule =
        policy
            .rule_for(observation.operation)
            .ok_or(TimeoutPolicyError::RequiredRuleMissing {
                operation: observation.operation,
            })?;

    if observation.elapsed_ms > rule.timeout_ms {
        return Err(TimeoutPolicyError::OperationTimedOut {
            decision: TimeoutDecision {
                operation: observation.operation,
                elapsed_ms: observation.elapsed_ms,
                timeout_ms: rule.timeout_ms,
                recovery_action: rule.recovery_action,
                next_state: next_state_for(rule.recovery_action),
            },
        });
    }

    Ok(())
}

pub fn default_safe_timeout_policy(bot_id: String) -> TimeoutPolicy {
    TimeoutPolicy {
        bot_id,
        rules: vec![
            TimeoutRule {
                operation: TimeoutOperation::ApiCall,
                timeout_ms: 250,
                max_retries: 2,
                recovery_action: TimeoutRecoveryAction::RetryLimited,
            },
            TimeoutRule {
                operation: TimeoutOperation::OrderSubmission,
                timeout_ms: 300,
                max_retries: 0,
                recovery_action: TimeoutRecoveryAction::AbortOperation,
            },
            TimeoutRule {
                operation: TimeoutOperation::Cancellation,
                timeout_ms: 300,
                max_retries: 0,
                recovery_action: TimeoutRecoveryAction::RevalidateState,
            },
            TimeoutRule {
                operation: TimeoutOperation::Reconciliation,
                timeout_ms: 500,
                max_retries: 0,
                recovery_action: TimeoutRecoveryAction::MoveToLocked,
            },
            TimeoutRule {
                operation: TimeoutOperation::WebSocketHeartbeat,
                timeout_ms: 10_000,
                max_retries: 0,
                recovery_action: TimeoutRecoveryAction::MoveToLocked,
            },
        ],
    }
}

const fn next_state_for(action: TimeoutRecoveryAction) -> BotState {
    match action {
        TimeoutRecoveryAction::AbortOperation => BotState::Error,
        TimeoutRecoveryAction::RetryLimited => BotState::Error,
        TimeoutRecoveryAction::RevalidateState => BotState::Locked,
        TimeoutRecoveryAction::MoveToLocked => BotState::Locked,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn policy() -> TimeoutPolicy {
        default_safe_timeout_policy("bot_btc_5m_001".to_string())
    }

    #[test]
    fn accepts_complete_default_timeout_policy() {
        let policy = policy();

        assert_eq!(policy.validate(), Ok(()));
        assert_eq!(
            policy.rule_for(TimeoutOperation::OrderSubmission),
            Some(&TimeoutRule {
                operation: TimeoutOperation::OrderSubmission,
                timeout_ms: 300,
                max_retries: 0,
                recovery_action: TimeoutRecoveryAction::AbortOperation,
            })
        );
    }

    #[test]
    fn accepts_operation_within_timeout() {
        assert_eq!(
            ensure_operation_within_timeout(
                Some(&policy()),
                TimedOperationObservation {
                    operation: TimeoutOperation::ApiCall,
                    elapsed_ms: 200,
                },
            ),
            Ok(())
        );
    }

    #[test]
    fn rejects_missing_policy() {
        assert_eq!(
            ensure_operation_within_timeout(
                None,
                TimedOperationObservation {
                    operation: TimeoutOperation::ApiCall,
                    elapsed_ms: 1,
                },
            ),
            Err(TimeoutPolicyError::PolicyMissing)
        );
    }

    #[test]
    fn rejects_policy_without_bot_id() {
        let mut policy = policy();
        policy.bot_id = " ".to_string();

        assert_eq!(
            policy.validate(),
            Err(TimeoutPolicyError::MissingField {
                field: TimeoutPolicyField::BotId,
            })
        );
    }

    #[test]
    fn rejects_missing_required_operation_rule() {
        let mut policy = policy();
        policy
            .rules
            .retain(|rule| rule.operation != TimeoutOperation::WebSocketHeartbeat);

        assert_eq!(
            policy.validate(),
            Err(TimeoutPolicyError::RequiredRuleMissing {
                operation: TimeoutOperation::WebSocketHeartbeat,
            })
        );
    }

    #[test]
    fn rejects_zero_timeout() {
        let mut policy = policy();
        policy.rules[0].timeout_ms = 0;

        assert_eq!(
            policy.validate(),
            Err(TimeoutPolicyError::InvalidTimeout {
                operation: TimeoutOperation::ApiCall,
            })
        );
    }

    #[test]
    fn rejects_retry_on_non_retry_action() {
        let mut policy = policy();
        policy.rules[1].max_retries = 1;

        assert_eq!(
            policy.validate(),
            Err(TimeoutPolicyError::RetryNotAllowed {
                operation: TimeoutOperation::OrderSubmission,
            })
        );
    }

    #[test]
    fn rejects_retry_limited_without_retry_limit() {
        let mut policy = policy();
        policy.rules[0].max_retries = 0;

        assert_eq!(
            policy.validate(),
            Err(TimeoutPolicyError::RetryLimitMissing {
                operation: TimeoutOperation::ApiCall,
            })
        );
    }

    #[test]
    fn times_out_api_call_with_limited_retry_action() {
        let error = ensure_operation_within_timeout(
            Some(&policy()),
            TimedOperationObservation {
                operation: TimeoutOperation::ApiCall,
                elapsed_ms: 251,
            },
        )
        .unwrap_err();

        assert_eq!(
            error,
            TimeoutPolicyError::OperationTimedOut {
                decision: TimeoutDecision {
                    operation: TimeoutOperation::ApiCall,
                    elapsed_ms: 251,
                    timeout_ms: 250,
                    recovery_action: TimeoutRecoveryAction::RetryLimited,
                    next_state: BotState::Error,
                },
            }
        );
        assert_eq!(error.controlled_failure_state(), BotState::Error);
    }

    #[test]
    fn times_out_order_submission_and_aborts() {
        assert_eq!(
            ensure_operation_within_timeout(
                Some(&policy()),
                TimedOperationObservation {
                    operation: TimeoutOperation::OrderSubmission,
                    elapsed_ms: 301,
                },
            ),
            Err(TimeoutPolicyError::OperationTimedOut {
                decision: TimeoutDecision {
                    operation: TimeoutOperation::OrderSubmission,
                    elapsed_ms: 301,
                    timeout_ms: 300,
                    recovery_action: TimeoutRecoveryAction::AbortOperation,
                    next_state: BotState::Error,
                },
            })
        );
    }

    #[test]
    fn times_out_cancellation_and_requires_revalidation() {
        assert_eq!(
            ensure_operation_within_timeout(
                Some(&policy()),
                TimedOperationObservation {
                    operation: TimeoutOperation::Cancellation,
                    elapsed_ms: 301,
                },
            ),
            Err(TimeoutPolicyError::OperationTimedOut {
                decision: TimeoutDecision {
                    operation: TimeoutOperation::Cancellation,
                    elapsed_ms: 301,
                    timeout_ms: 300,
                    recovery_action: TimeoutRecoveryAction::RevalidateState,
                    next_state: BotState::Locked,
                },
            })
        );
    }

    #[test]
    fn times_out_reconciliation_and_locks() {
        assert_eq!(
            ensure_operation_within_timeout(
                Some(&policy()),
                TimedOperationObservation {
                    operation: TimeoutOperation::Reconciliation,
                    elapsed_ms: 501,
                },
            ),
            Err(TimeoutPolicyError::OperationTimedOut {
                decision: TimeoutDecision {
                    operation: TimeoutOperation::Reconciliation,
                    elapsed_ms: 501,
                    timeout_ms: 500,
                    recovery_action: TimeoutRecoveryAction::MoveToLocked,
                    next_state: BotState::Locked,
                },
            })
        );
    }

    #[test]
    fn times_out_websocket_heartbeat_and_locks() {
        assert_eq!(
            ensure_operation_within_timeout(
                Some(&policy()),
                TimedOperationObservation {
                    operation: TimeoutOperation::WebSocketHeartbeat,
                    elapsed_ms: 10_001,
                },
            ),
            Err(TimeoutPolicyError::OperationTimedOut {
                decision: TimeoutDecision {
                    operation: TimeoutOperation::WebSocketHeartbeat,
                    elapsed_ms: 10_001,
                    timeout_ms: 10_000,
                    recovery_action: TimeoutRecoveryAction::MoveToLocked,
                    next_state: BotState::Locked,
                },
            })
        );
    }

    #[test]
    fn timeout_operations_render_canonical_names() {
        let cases = [
            (TimeoutOperation::ApiCall, "API_CALL"),
            (TimeoutOperation::OrderSubmission, "ORDER_SUBMISSION"),
            (TimeoutOperation::Cancellation, "CANCELLATION"),
            (TimeoutOperation::Reconciliation, "RECONCILIATION"),
            (TimeoutOperation::WebSocketHeartbeat, "WEB_SOCKET_HEARTBEAT"),
        ];

        for (operation, canonical) in cases {
            assert_eq!(operation.as_str(), canonical);
            assert_eq!(operation.to_string(), canonical);
        }
    }
}
