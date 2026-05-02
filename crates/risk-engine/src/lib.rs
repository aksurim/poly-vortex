//! Risk engine crate.
//!
//! Boundary: evaluate risk limits, circuit breakers, and safety locks.
//! This crate must not execute orders or access trading credentials.

use core::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RiskOperationalState {
    Init,
    Ready,
    Monitoring,
    Entering,
    InPosition,
    Exiting,
    Error,
    Locked,
    Stopped,
}

impl RiskOperationalState {
    pub const fn allows_new_entry(self) -> bool {
        matches!(self, Self::Ready | Self::Monitoring)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BotRiskLimits {
    pub max_position_size_scaled: u128,
    pub max_daily_loss_scaled: u128,
    pub max_trades_per_day: u32,
    pub latency_limit_ms: u64,
}

impl BotRiskLimits {
    pub const DEFAULT_SAFE: Self = Self {
        max_position_size_scaled: 1,
        max_daily_loss_scaled: 1,
        max_trades_per_day: 1,
        latency_limit_ms: 50,
    };

    pub const fn validate(self) -> Result<(), RiskLimitError> {
        if self.max_position_size_scaled == 0
            || self.max_daily_loss_scaled == 0
            || self.max_trades_per_day == 0
            || self.latency_limit_ms == 0
        {
            return Err(RiskLimitError::InvalidLimits);
        }

        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RiskSnapshot {
    pub current_position_size_scaled: u128,
    pub proposed_order_size_scaled: u128,
    pub realized_daily_loss_scaled: u128,
    pub projected_order_loss_scaled: u128,
    pub trades_executed_today: u32,
    pub observed_latency_ms: u64,
    pub state: RiskOperationalState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RiskApproval {
    pub projected_position_size_scaled: u128,
    pub projected_daily_loss_scaled: u128,
    pub projected_trades_today: u32,
    pub observed_latency_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RiskLimitError {
    InvalidLimits,
    StateDoesNotAllowEntry,
    ZeroOrderSize,
    PositionLimitExceeded,
    DailyLossLimitExceeded,
    TradeLimitExceeded,
    LatencyLimitExceeded,
    ArithmeticOverflow,
}

impl RiskLimitError {
    pub const fn blocks_entry(self) -> bool {
        true
    }
}

impl fmt::Display for RiskLimitError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidLimits => formatter.write_str("risk limits are invalid"),
            Self::StateDoesNotAllowEntry => {
                formatter.write_str("risk state does not allow a new entry")
            }
            Self::ZeroOrderSize => formatter.write_str("risk order size is zero"),
            Self::PositionLimitExceeded => formatter.write_str("risk position limit exceeded"),
            Self::DailyLossLimitExceeded => formatter.write_str("risk daily loss limit exceeded"),
            Self::TradeLimitExceeded => formatter.write_str("risk trade limit exceeded"),
            Self::LatencyLimitExceeded => formatter.write_str("risk latency limit exceeded"),
            Self::ArithmeticOverflow => formatter.write_str("risk arithmetic overflow"),
        }
    }
}

impl core::error::Error for RiskLimitError {}

pub fn evaluate_bot_risk_limits(
    snapshot: RiskSnapshot,
    limits: BotRiskLimits,
) -> Result<RiskApproval, RiskLimitError> {
    limits.validate()?;

    if !snapshot.state.allows_new_entry() {
        return Err(RiskLimitError::StateDoesNotAllowEntry);
    }

    if snapshot.proposed_order_size_scaled == 0 {
        return Err(RiskLimitError::ZeroOrderSize);
    }

    let projected_position_size_scaled = snapshot
        .current_position_size_scaled
        .checked_add(snapshot.proposed_order_size_scaled)
        .ok_or(RiskLimitError::ArithmeticOverflow)?;

    if projected_position_size_scaled > limits.max_position_size_scaled {
        return Err(RiskLimitError::PositionLimitExceeded);
    }

    let projected_daily_loss_scaled = snapshot
        .realized_daily_loss_scaled
        .checked_add(snapshot.projected_order_loss_scaled)
        .ok_or(RiskLimitError::ArithmeticOverflow)?;

    if projected_daily_loss_scaled > limits.max_daily_loss_scaled {
        return Err(RiskLimitError::DailyLossLimitExceeded);
    }

    let projected_trades_today = snapshot
        .trades_executed_today
        .checked_add(1)
        .ok_or(RiskLimitError::ArithmeticOverflow)?;

    if projected_trades_today > limits.max_trades_per_day {
        return Err(RiskLimitError::TradeLimitExceeded);
    }

    if snapshot.observed_latency_ms > limits.latency_limit_ms {
        return Err(RiskLimitError::LatencyLimitExceeded);
    }

    Ok(RiskApproval {
        projected_position_size_scaled,
        projected_daily_loss_scaled,
        projected_trades_today,
        observed_latency_ms: snapshot.observed_latency_ms,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CircuitBreakerPolicy {
    pub max_consecutive_losses: u32,
    pub latency_limit_ms: u64,
}

impl CircuitBreakerPolicy {
    pub const DEFAULT_SAFE: Self = Self {
        max_consecutive_losses: 3,
        latency_limit_ms: 50,
    };

    pub const fn validate(self) -> Result<(), CircuitBreakerError> {
        if self.max_consecutive_losses == 0 || self.latency_limit_ms == 0 {
            return Err(CircuitBreakerError::InvalidPolicy);
        }

        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CriticalErrorKind {
    ApiUnavailable,
    SignatureFailure,
    StateDivergence,
    PersistenceFailure,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CircuitBreakerSnapshot {
    pub consecutive_losses: u32,
    pub observed_latency_ms: u64,
    pub critical_error: Option<CriticalErrorKind>,
    pub state: RiskOperationalState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CircuitBreakerAction {
    Continue,
    Stop,
    Lock,
}

impl CircuitBreakerAction {
    pub const fn allows_new_order(self) -> bool {
        matches!(self, Self::Continue)
    }

    pub const fn target_state(self) -> RiskOperationalState {
        match self {
            Self::Continue => RiskOperationalState::Monitoring,
            Self::Stop => RiskOperationalState::Stopped,
            Self::Lock => RiskOperationalState::Locked,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CircuitBreakerReason {
    ConsecutiveLosses,
    LatencyExceeded,
    CriticalError { kind: CriticalErrorKind },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CircuitBreakerDecision {
    pub action: CircuitBreakerAction,
    pub reason: Option<CircuitBreakerReason>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CircuitBreakerError {
    InvalidPolicy,
}

impl fmt::Display for CircuitBreakerError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPolicy => formatter.write_str("circuit breaker policy is invalid"),
        }
    }
}

impl core::error::Error for CircuitBreakerError {}

pub fn evaluate_circuit_breakers(
    snapshot: CircuitBreakerSnapshot,
    policy: CircuitBreakerPolicy,
) -> Result<CircuitBreakerDecision, CircuitBreakerError> {
    policy.validate()?;

    if let Some(kind) = snapshot.critical_error {
        return Ok(CircuitBreakerDecision {
            action: CircuitBreakerAction::Lock,
            reason: Some(CircuitBreakerReason::CriticalError { kind }),
        });
    }

    if snapshot.observed_latency_ms > policy.latency_limit_ms {
        return Ok(CircuitBreakerDecision {
            action: CircuitBreakerAction::Stop,
            reason: Some(CircuitBreakerReason::LatencyExceeded),
        });
    }

    if snapshot.consecutive_losses >= policy.max_consecutive_losses {
        return Ok(CircuitBreakerDecision {
            action: CircuitBreakerAction::Stop,
            reason: Some(CircuitBreakerReason::ConsecutiveLosses),
        });
    }

    Ok(CircuitBreakerDecision {
        action: CircuitBreakerAction::Continue,
        reason: None,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KillSwitchCommand {
    Activate,
    AlreadyActive,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KillSwitchContext {
    pub command: KillSwitchCommand,
    pub state: RiskOperationalState,
    pub has_open_orders: bool,
    pub real_orders_authorized: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KillSwitchCancelPlan {
    NotNeeded,
    SimulatedOnly,
    BestEffortRealCancel,
    BlockedRealCancelNotAuthorized,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KillSwitchDecision {
    pub target_state: RiskOperationalState,
    pub blocks_new_entries: bool,
    pub cancel_plan: KillSwitchCancelPlan,
    pub requires_reconciliation: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KillSwitchError {
    InvalidState,
}

impl fmt::Display for KillSwitchError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidState => formatter.write_str("kill switch state is invalid"),
        }
    }
}

impl core::error::Error for KillSwitchError {}

pub fn evaluate_kill_switch(
    context: KillSwitchContext,
) -> Result<KillSwitchDecision, KillSwitchError> {
    if context.state == RiskOperationalState::Init {
        return Err(KillSwitchError::InvalidState);
    }

    let cancel_plan = if !context.has_open_orders {
        KillSwitchCancelPlan::NotNeeded
    } else if context.real_orders_authorized {
        KillSwitchCancelPlan::BestEffortRealCancel
    } else {
        match context.state {
            RiskOperationalState::Entering | RiskOperationalState::Exiting => {
                KillSwitchCancelPlan::BlockedRealCancelNotAuthorized
            }
            _ => KillSwitchCancelPlan::SimulatedOnly,
        }
    };

    Ok(KillSwitchDecision {
        target_state: RiskOperationalState::Locked,
        blocks_new_entries: true,
        cancel_plan,
        requires_reconciliation: matches!(
            cancel_plan,
            KillSwitchCancelPlan::BestEffortRealCancel
                | KillSwitchCancelPlan::BlockedRealCancelNotAuthorized
        ),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn limits() -> BotRiskLimits {
        BotRiskLimits {
            max_position_size_scaled: 10_000,
            max_daily_loss_scaled: 2_000,
            max_trades_per_day: 3,
            latency_limit_ms: 50,
        }
    }

    fn risk_snapshot() -> RiskSnapshot {
        RiskSnapshot {
            current_position_size_scaled: 4_000,
            proposed_order_size_scaled: 1_000,
            realized_daily_loss_scaled: 500,
            projected_order_loss_scaled: 250,
            trades_executed_today: 1,
            observed_latency_ms: 25,
            state: RiskOperationalState::Monitoring,
        }
    }

    fn breaker_snapshot() -> CircuitBreakerSnapshot {
        CircuitBreakerSnapshot {
            consecutive_losses: 0,
            observed_latency_ms: 25,
            critical_error: None,
            state: RiskOperationalState::Monitoring,
        }
    }

    #[test]
    fn approves_risk_when_all_limits_pass() {
        let approval = evaluate_bot_risk_limits(risk_snapshot(), limits()).unwrap();

        assert_eq!(approval.projected_position_size_scaled, 5_000);
        assert_eq!(approval.projected_daily_loss_scaled, 750);
        assert_eq!(approval.projected_trades_today, 2);
        assert_eq!(approval.observed_latency_ms, 25);
    }

    #[test]
    fn rejects_position_limit_exceeded() {
        let snapshot = RiskSnapshot {
            proposed_order_size_scaled: 7_000,
            ..risk_snapshot()
        };

        let error = evaluate_bot_risk_limits(snapshot, limits()).unwrap_err();

        assert_eq!(error, RiskLimitError::PositionLimitExceeded);
        assert!(error.blocks_entry());
    }

    #[test]
    fn rejects_daily_loss_limit_exceeded() {
        let snapshot = RiskSnapshot {
            projected_order_loss_scaled: 1_600,
            ..risk_snapshot()
        };

        let error = evaluate_bot_risk_limits(snapshot, limits()).unwrap_err();

        assert_eq!(error, RiskLimitError::DailyLossLimitExceeded);
    }

    #[test]
    fn rejects_trade_limit_exceeded() {
        let snapshot = RiskSnapshot {
            trades_executed_today: 3,
            ..risk_snapshot()
        };

        let error = evaluate_bot_risk_limits(snapshot, limits()).unwrap_err();

        assert_eq!(error, RiskLimitError::TradeLimitExceeded);
    }

    #[test]
    fn rejects_latency_limit_exceeded() {
        let snapshot = RiskSnapshot {
            observed_latency_ms: 51,
            ..risk_snapshot()
        };

        let error = evaluate_bot_risk_limits(snapshot, limits()).unwrap_err();

        assert_eq!(error, RiskLimitError::LatencyLimitExceeded);
    }

    #[test]
    fn rejects_zero_order_size() {
        let snapshot = RiskSnapshot {
            proposed_order_size_scaled: 0,
            ..risk_snapshot()
        };

        let error = evaluate_bot_risk_limits(snapshot, limits()).unwrap_err();

        assert_eq!(error, RiskLimitError::ZeroOrderSize);
    }

    #[test]
    fn rejects_entry_when_state_is_not_ready_or_monitoring() {
        let snapshot = RiskSnapshot {
            state: RiskOperationalState::InPosition,
            ..risk_snapshot()
        };

        let error = evaluate_bot_risk_limits(snapshot, limits()).unwrap_err();

        assert_eq!(error, RiskLimitError::StateDoesNotAllowEntry);
    }

    #[test]
    fn rejects_invalid_risk_limits() {
        let invalid = BotRiskLimits {
            max_position_size_scaled: 0,
            ..limits()
        };

        let error = evaluate_bot_risk_limits(risk_snapshot(), invalid).unwrap_err();

        assert_eq!(error, RiskLimitError::InvalidLimits);
    }

    #[test]
    fn locks_on_critical_api_error() {
        let snapshot = CircuitBreakerSnapshot {
            critical_error: Some(CriticalErrorKind::ApiUnavailable),
            ..breaker_snapshot()
        };

        let decision =
            evaluate_circuit_breakers(snapshot, CircuitBreakerPolicy::DEFAULT_SAFE).unwrap();

        assert_eq!(decision.action, CircuitBreakerAction::Lock);
        assert_eq!(
            decision.reason,
            Some(CircuitBreakerReason::CriticalError {
                kind: CriticalErrorKind::ApiUnavailable
            })
        );
        assert!(!decision.action.allows_new_order());
        assert_eq!(decision.action.target_state(), RiskOperationalState::Locked);
    }

    #[test]
    fn locks_on_signature_failure() {
        let snapshot = CircuitBreakerSnapshot {
            critical_error: Some(CriticalErrorKind::SignatureFailure),
            ..breaker_snapshot()
        };

        let decision =
            evaluate_circuit_breakers(snapshot, CircuitBreakerPolicy::DEFAULT_SAFE).unwrap();

        assert_eq!(decision.action, CircuitBreakerAction::Lock);
        assert_eq!(
            decision.reason,
            Some(CircuitBreakerReason::CriticalError {
                kind: CriticalErrorKind::SignatureFailure
            })
        );
    }

    #[test]
    fn stops_after_three_consecutive_losses() {
        let snapshot = CircuitBreakerSnapshot {
            consecutive_losses: 3,
            ..breaker_snapshot()
        };

        let decision =
            evaluate_circuit_breakers(snapshot, CircuitBreakerPolicy::DEFAULT_SAFE).unwrap();

        assert_eq!(decision.action, CircuitBreakerAction::Stop);
        assert_eq!(
            decision.reason,
            Some(CircuitBreakerReason::ConsecutiveLosses)
        );
        assert_eq!(
            decision.action.target_state(),
            RiskOperationalState::Stopped
        );
    }

    #[test]
    fn stops_on_latency_spike() {
        let snapshot = CircuitBreakerSnapshot {
            observed_latency_ms: 51,
            ..breaker_snapshot()
        };

        let decision =
            evaluate_circuit_breakers(snapshot, CircuitBreakerPolicy::DEFAULT_SAFE).unwrap();

        assert_eq!(decision.action, CircuitBreakerAction::Stop);
        assert_eq!(decision.reason, Some(CircuitBreakerReason::LatencyExceeded));
    }

    #[test]
    fn continues_when_no_breaker_is_triggered() {
        let decision =
            evaluate_circuit_breakers(breaker_snapshot(), CircuitBreakerPolicy::DEFAULT_SAFE)
                .unwrap();

        assert_eq!(decision.action, CircuitBreakerAction::Continue);
        assert_eq!(decision.reason, None);
        assert!(decision.action.allows_new_order());
    }

    #[test]
    fn rejects_invalid_circuit_breaker_policy() {
        let policy = CircuitBreakerPolicy {
            max_consecutive_losses: 0,
            ..CircuitBreakerPolicy::DEFAULT_SAFE
        };

        let error = evaluate_circuit_breakers(breaker_snapshot(), policy).unwrap_err();

        assert_eq!(error, CircuitBreakerError::InvalidPolicy);
    }

    #[test]
    fn kill_switch_without_position_or_order_locks_without_cancel() {
        let decision = evaluate_kill_switch(KillSwitchContext {
            command: KillSwitchCommand::Activate,
            state: RiskOperationalState::Monitoring,
            has_open_orders: false,
            real_orders_authorized: false,
        })
        .unwrap();

        assert_eq!(decision.target_state, RiskOperationalState::Locked);
        assert!(decision.blocks_new_entries);
        assert_eq!(decision.cancel_plan, KillSwitchCancelPlan::NotNeeded);
        assert!(!decision.requires_reconciliation);
    }

    #[test]
    fn kill_switch_with_open_simulated_order_uses_simulated_cancel_only() {
        let decision = evaluate_kill_switch(KillSwitchContext {
            command: KillSwitchCommand::Activate,
            state: RiskOperationalState::Monitoring,
            has_open_orders: true,
            real_orders_authorized: false,
        })
        .unwrap();

        assert_eq!(decision.cancel_plan, KillSwitchCancelPlan::SimulatedOnly);
        assert!(!decision.requires_reconciliation);
    }

    #[test]
    fn kill_switch_during_entering_blocks_real_cancel_when_not_authorized() {
        let decision = evaluate_kill_switch(KillSwitchContext {
            command: KillSwitchCommand::Activate,
            state: RiskOperationalState::Entering,
            has_open_orders: true,
            real_orders_authorized: false,
        })
        .unwrap();

        assert_eq!(
            decision.cancel_plan,
            KillSwitchCancelPlan::BlockedRealCancelNotAuthorized
        );
        assert!(decision.requires_reconciliation);
    }

    #[test]
    fn kill_switch_during_exiting_blocks_real_cancel_when_not_authorized() {
        let decision = evaluate_kill_switch(KillSwitchContext {
            command: KillSwitchCommand::Activate,
            state: RiskOperationalState::Exiting,
            has_open_orders: true,
            real_orders_authorized: false,
        })
        .unwrap();

        assert_eq!(
            decision.cancel_plan,
            KillSwitchCancelPlan::BlockedRealCancelNotAuthorized
        );
        assert!(decision.requires_reconciliation);
    }

    #[test]
    fn kill_switch_with_real_orders_authorized_plans_best_effort_cancel() {
        let decision = evaluate_kill_switch(KillSwitchContext {
            command: KillSwitchCommand::Activate,
            state: RiskOperationalState::Entering,
            has_open_orders: true,
            real_orders_authorized: true,
        })
        .unwrap();

        assert_eq!(
            decision.cancel_plan,
            KillSwitchCancelPlan::BestEffortRealCancel
        );
        assert!(decision.requires_reconciliation);
    }

    #[test]
    fn kill_switch_rejects_init_state() {
        let error = evaluate_kill_switch(KillSwitchContext {
            command: KillSwitchCommand::Activate,
            state: RiskOperationalState::Init,
            has_open_orders: false,
            real_orders_authorized: false,
        })
        .unwrap_err();

        assert_eq!(error, KillSwitchError::InvalidState);
    }
}
