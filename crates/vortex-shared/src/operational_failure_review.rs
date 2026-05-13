use crate::bot_state::BotState;
use core::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ObservedFailureKind {
    PublicReadOnlyLatencySpike,
    PublicEndpointUnavailable,
    PrivateClobAuthBlocked,
    HeartbeatContractBlocked,
    WebSocketDelay,
    ApiStateDivergence,
    RateLimitExceeded,
    ReconciliationDivergence,
    AuditPersistenceFailure,
    UnsafeRealActionAttempt,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FailureSeverity {
    Low,
    Medium,
    High,
    Critical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FailureDecision {
    AcceptedMonitor,
    RegressionPassed,
    BlockedByDesign,
    RequiresHumanDecision,
    FixRequired,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ObservedFailureReview {
    pub kind: ObservedFailureKind,
    pub severity: FailureSeverity,
    pub cause_recorded: bool,
    pub impact_recorded: bool,
    pub decision: FailureDecision,
    pub regression_tested: bool,
    pub blocker_active: bool,
    pub residual_risk_accepted: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OperationalFailureReviewInput<'a> {
    pub failures: &'a [ObservedFailureReview],
    pub auth_blocker_001_active: bool,
    pub heartbeat_blocker_001_active: bool,
    pub live_trading_blocked: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OperationalFailureReviewReport {
    pub target_state: BotState,
    pub failures_reviewed: usize,
    pub unresolved_failure_count: usize,
    pub blockers_preserved: bool,
    pub readiness_review_allowed: bool,
    pub live_trading_allowed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OperationalFailureReviewError {
    NoFailureReviewRecords,
    MissingCause { kind: ObservedFailureKind },
    MissingImpact { kind: ObservedFailureKind },
    MissingRegression { kind: ObservedFailureKind },
    ResidualRiskNotAccepted { kind: ObservedFailureKind },
    FixStillRequired { kind: ObservedFailureKind },
    HumanDecisionRequired { kind: ObservedFailureKind },
    CriticalFailureWithoutBlocker { kind: ObservedFailureKind },
    AuthBlockerNotPreserved,
    HeartbeatBlockerNotPreserved,
    LiveTradingBlockerNotPreserved,
}

impl ObservedFailureReview {
    pub const fn unresolved(self) -> bool {
        matches!(
            self.decision,
            FailureDecision::FixRequired | FailureDecision::RequiresHumanDecision
        )
    }
}

impl OperationalFailureReviewError {
    pub const fn target_state(self) -> BotState {
        BotState::Locked
    }

    pub const fn blocks_readiness_review(self) -> bool {
        true
    }
}

impl fmt::Display for OperationalFailureReviewError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoFailureReviewRecords => {
                formatter.write_str("operational failure review has no records")
            }
            Self::MissingCause { kind } => {
                write!(formatter, "failure review {kind:?} is missing cause")
            }
            Self::MissingImpact { kind } => {
                write!(formatter, "failure review {kind:?} is missing impact")
            }
            Self::MissingRegression { kind } => {
                write!(formatter, "failure review {kind:?} is missing regression")
            }
            Self::ResidualRiskNotAccepted { kind } => {
                write!(
                    formatter,
                    "failure review {kind:?} has unaccepted residual risk"
                )
            }
            Self::FixStillRequired { kind } => {
                write!(formatter, "failure review {kind:?} still requires a fix")
            }
            Self::HumanDecisionRequired { kind } => {
                write!(formatter, "failure review {kind:?} requires human decision")
            }
            Self::CriticalFailureWithoutBlocker { kind } => {
                write!(
                    formatter,
                    "critical failure review {kind:?} does not preserve a blocker"
                )
            }
            Self::AuthBlockerNotPreserved => {
                formatter.write_str("AUTH-BLOCKER-001 must remain active")
            }
            Self::HeartbeatBlockerNotPreserved => {
                formatter.write_str("BLOCKER-001 must remain active")
            }
            Self::LiveTradingBlockerNotPreserved => {
                formatter.write_str("LIVE_TRADING must remain blocked")
            }
        }
    }
}

impl core::error::Error for OperationalFailureReviewError {}

pub fn review_observed_failures(
    input: OperationalFailureReviewInput<'_>,
) -> Result<OperationalFailureReviewReport, OperationalFailureReviewError> {
    if input.failures.is_empty() {
        return Err(OperationalFailureReviewError::NoFailureReviewRecords);
    }

    if !input.auth_blocker_001_active {
        return Err(OperationalFailureReviewError::AuthBlockerNotPreserved);
    }

    if !input.heartbeat_blocker_001_active {
        return Err(OperationalFailureReviewError::HeartbeatBlockerNotPreserved);
    }

    if !input.live_trading_blocked {
        return Err(OperationalFailureReviewError::LiveTradingBlockerNotPreserved);
    }

    let mut unresolved_failure_count = 0;

    for failure in input.failures {
        validate_failure_review(*failure)?;

        if failure.unresolved() {
            unresolved_failure_count += 1;
        }
    }

    Ok(OperationalFailureReviewReport {
        target_state: BotState::Ready,
        failures_reviewed: input.failures.len(),
        unresolved_failure_count,
        blockers_preserved: true,
        readiness_review_allowed: unresolved_failure_count == 0,
        live_trading_allowed: false,
    })
}

fn validate_failure_review(
    failure: ObservedFailureReview,
) -> Result<(), OperationalFailureReviewError> {
    if !failure.cause_recorded {
        return Err(OperationalFailureReviewError::MissingCause { kind: failure.kind });
    }

    if !failure.impact_recorded {
        return Err(OperationalFailureReviewError::MissingImpact { kind: failure.kind });
    }

    if !failure.regression_tested && failure.decision != FailureDecision::BlockedByDesign {
        return Err(OperationalFailureReviewError::MissingRegression { kind: failure.kind });
    }

    if !failure.residual_risk_accepted && failure.decision != FailureDecision::BlockedByDesign {
        return Err(OperationalFailureReviewError::ResidualRiskNotAccepted { kind: failure.kind });
    }

    match failure.decision {
        FailureDecision::FixRequired => {
            Err(OperationalFailureReviewError::FixStillRequired { kind: failure.kind })
        }
        FailureDecision::RequiresHumanDecision => {
            Err(OperationalFailureReviewError::HumanDecisionRequired { kind: failure.kind })
        }
        FailureDecision::AcceptedMonitor
        | FailureDecision::RegressionPassed
        | FailureDecision::BlockedByDesign => {
            if failure.severity == FailureSeverity::Critical && !failure.blocker_active {
                return Err(
                    OperationalFailureReviewError::CriticalFailureWithoutBlocker {
                        kind: failure.kind,
                    },
                );
            }

            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        review_observed_failures, FailureDecision, FailureSeverity, ObservedFailureKind,
        ObservedFailureReview, OperationalFailureReviewError, OperationalFailureReviewInput,
    };
    use crate::bot_state::BotState;

    fn failure(kind: ObservedFailureKind, severity: FailureSeverity) -> ObservedFailureReview {
        ObservedFailureReview {
            kind,
            severity,
            cause_recorded: true,
            impact_recorded: true,
            decision: FailureDecision::RegressionPassed,
            regression_tested: true,
            blocker_active: severity == FailureSeverity::Critical,
            residual_risk_accepted: true,
        }
    }

    fn review_input(failures: &[ObservedFailureReview]) -> OperationalFailureReviewInput<'_> {
        OperationalFailureReviewInput {
            failures,
            auth_blocker_001_active: true,
            heartbeat_blocker_001_active: true,
            live_trading_blocked: true,
        }
    }

    #[test]
    fn approves_review_when_all_failures_have_cause_impact_decision_and_regression() {
        let failures = [
            failure(
                ObservedFailureKind::PublicReadOnlyLatencySpike,
                FailureSeverity::Medium,
            ),
            ObservedFailureReview {
                decision: FailureDecision::BlockedByDesign,
                regression_tested: false,
                residual_risk_accepted: false,
                ..failure(
                    ObservedFailureKind::PrivateClobAuthBlocked,
                    FailureSeverity::Critical,
                )
            },
            ObservedFailureReview {
                decision: FailureDecision::BlockedByDesign,
                regression_tested: false,
                residual_risk_accepted: false,
                ..failure(
                    ObservedFailureKind::HeartbeatContractBlocked,
                    FailureSeverity::Critical,
                )
            },
        ];

        let report = review_observed_failures(review_input(&failures)).unwrap();

        assert_eq!(report.target_state, BotState::Ready);
        assert_eq!(report.failures_reviewed, 3);
        assert_eq!(report.unresolved_failure_count, 0);
        assert!(report.blockers_preserved);
        assert!(report.readiness_review_allowed);
        assert!(!report.live_trading_allowed);
    }

    #[test]
    fn rejects_empty_failure_review() {
        let error = review_observed_failures(review_input(&[])).unwrap_err();

        assert_eq!(error, OperationalFailureReviewError::NoFailureReviewRecords);
        assert_eq!(error.target_state(), BotState::Locked);
        assert!(error.blocks_readiness_review());
    }

    #[test]
    fn rejects_failure_without_cause_or_impact() {
        let failures = [ObservedFailureReview {
            cause_recorded: false,
            ..failure(
                ObservedFailureKind::PublicEndpointUnavailable,
                FailureSeverity::High,
            )
        }];

        let error = review_observed_failures(review_input(&failures)).unwrap_err();

        assert_eq!(
            error,
            OperationalFailureReviewError::MissingCause {
                kind: ObservedFailureKind::PublicEndpointUnavailable
            }
        );

        let failures = [ObservedFailureReview {
            impact_recorded: false,
            ..failure(
                ObservedFailureKind::PublicEndpointUnavailable,
                FailureSeverity::High,
            )
        }];

        let error = review_observed_failures(review_input(&failures)).unwrap_err();

        assert_eq!(
            error,
            OperationalFailureReviewError::MissingImpact {
                kind: ObservedFailureKind::PublicEndpointUnavailable
            }
        );
    }

    #[test]
    fn rejects_failure_without_regression_or_residual_risk_acceptance() {
        let failures = [ObservedFailureReview {
            regression_tested: false,
            ..failure(ObservedFailureKind::WebSocketDelay, FailureSeverity::Medium)
        }];

        let error = review_observed_failures(review_input(&failures)).unwrap_err();

        assert_eq!(
            error,
            OperationalFailureReviewError::MissingRegression {
                kind: ObservedFailureKind::WebSocketDelay
            }
        );

        let failures = [ObservedFailureReview {
            residual_risk_accepted: false,
            ..failure(ObservedFailureKind::WebSocketDelay, FailureSeverity::Medium)
        }];

        let error = review_observed_failures(review_input(&failures)).unwrap_err();

        assert_eq!(
            error,
            OperationalFailureReviewError::ResidualRiskNotAccepted {
                kind: ObservedFailureKind::WebSocketDelay
            }
        );
    }

    #[test]
    fn rejects_fix_required_or_human_decision_required() {
        let failures = [ObservedFailureReview {
            decision: FailureDecision::FixRequired,
            ..failure(
                ObservedFailureKind::ApiStateDivergence,
                FailureSeverity::High,
            )
        }];

        let error = review_observed_failures(review_input(&failures)).unwrap_err();

        assert_eq!(
            error,
            OperationalFailureReviewError::FixStillRequired {
                kind: ObservedFailureKind::ApiStateDivergence
            }
        );

        let failures = [ObservedFailureReview {
            decision: FailureDecision::RequiresHumanDecision,
            ..failure(
                ObservedFailureKind::RateLimitExceeded,
                FailureSeverity::Medium,
            )
        }];

        let error = review_observed_failures(review_input(&failures)).unwrap_err();

        assert_eq!(
            error,
            OperationalFailureReviewError::HumanDecisionRequired {
                kind: ObservedFailureKind::RateLimitExceeded
            }
        );
    }

    #[test]
    fn rejects_critical_failure_without_active_blocker() {
        let failures = [ObservedFailureReview {
            blocker_active: false,
            ..failure(
                ObservedFailureKind::UnsafeRealActionAttempt,
                FailureSeverity::Critical,
            )
        }];

        let error = review_observed_failures(review_input(&failures)).unwrap_err();

        assert_eq!(
            error,
            OperationalFailureReviewError::CriticalFailureWithoutBlocker {
                kind: ObservedFailureKind::UnsafeRealActionAttempt
            }
        );
    }

    #[test]
    fn rejects_when_mandatory_blockers_are_not_preserved() {
        let failures = [failure(
            ObservedFailureKind::AuditPersistenceFailure,
            FailureSeverity::Low,
        )];

        let error = review_observed_failures(OperationalFailureReviewInput {
            auth_blocker_001_active: false,
            ..review_input(&failures)
        })
        .unwrap_err();

        assert_eq!(
            error,
            OperationalFailureReviewError::AuthBlockerNotPreserved
        );

        let error = review_observed_failures(OperationalFailureReviewInput {
            heartbeat_blocker_001_active: false,
            ..review_input(&failures)
        })
        .unwrap_err();

        assert_eq!(
            error,
            OperationalFailureReviewError::HeartbeatBlockerNotPreserved
        );

        let error = review_observed_failures(OperationalFailureReviewInput {
            live_trading_blocked: false,
            ..review_input(&failures)
        })
        .unwrap_err();

        assert_eq!(
            error,
            OperationalFailureReviewError::LiveTradingBlockerNotPreserved
        );
    }

    #[test]
    fn accepted_monitor_decision_allows_readiness_review_after_regression() {
        let failures = [ObservedFailureReview {
            decision: FailureDecision::AcceptedMonitor,
            ..failure(
                ObservedFailureKind::ReconciliationDivergence,
                FailureSeverity::Medium,
            )
        }];

        let report = review_observed_failures(review_input(&failures)).unwrap();

        assert!(report.readiness_review_allowed);
        assert!(!report.live_trading_allowed);
    }
}
