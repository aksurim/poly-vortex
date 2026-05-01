use crate::bot_state::BotState;
use core::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReconciliationInput {
    pub local_state: SourceStateSnapshot,
    pub api_state: SourceStateSnapshot,
    pub websocket_state: SourceStateSnapshot,
    pub open_orders: OpenOrdersSnapshot,
    pub position: PositionSnapshot,
    pub balance: BalanceSnapshot,
    pub max_source_age_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SourceStateSnapshot {
    pub source: ReconciliationSource,
    pub state: Option<BotState>,
    pub age_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OpenOrdersSnapshot {
    pub open_orders_count: Option<u32>,
    pub age_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PositionSnapshot {
    pub confirmed_position_units: Option<u64>,
    pub age_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BalanceSnapshot {
    pub available_balance_units: Option<u64>,
    pub age_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReconciliationSource {
    LocalState,
    ApiState,
    WebSocketState,
    OpenOrders,
    Position,
    Balance,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReconciliationDecision {
    Continue {
        authoritative_state: BotState,
    },
    Revalidate {
        authoritative_state: BotState,
        reason: ReconciliationReason,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReconciliationReason {
    WebSocketLagged,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReconciliationFailureAction {
    MoveToError,
    MoveToLocked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReconciliationError {
    MissingSource {
        source: ReconciliationSource,
        action: ReconciliationFailureAction,
    },
    StaleSource {
        source: ReconciliationSource,
        age_ms: u64,
        max_age_ms: u64,
        action: ReconciliationFailureAction,
    },
    LocalApiStateDivergence {
        local_state: BotState,
        api_state: BotState,
        action: ReconciliationFailureAction,
    },
    UnexpectedOpenOrders {
        state: BotState,
        open_orders_count: u32,
        action: ReconciliationFailureAction,
    },
    MissingConfirmedPosition {
        state: BotState,
        action: ReconciliationFailureAction,
    },
    UnexpectedConfirmedPosition {
        state: BotState,
        confirmed_position_units: u64,
        action: ReconciliationFailureAction,
    },
    MissingAvailableBalance {
        action: ReconciliationFailureAction,
    },
}

impl ReconciliationError {
    pub const fn requires_audit_log(&self) -> bool {
        true
    }

    pub const fn failure_action(&self) -> ReconciliationFailureAction {
        match self {
            Self::MissingSource { action, .. }
            | Self::StaleSource { action, .. }
            | Self::LocalApiStateDivergence { action, .. }
            | Self::UnexpectedOpenOrders { action, .. }
            | Self::MissingConfirmedPosition { action, .. }
            | Self::UnexpectedConfirmedPosition { action, .. }
            | Self::MissingAvailableBalance { action } => *action,
        }
    }
}

impl fmt::Display for ReconciliationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingSource { source, .. } => {
                write!(formatter, "reconciliation source {source:?} is missing")
            }
            Self::StaleSource {
                source,
                age_ms,
                max_age_ms,
                ..
            } => write!(
                formatter,
                "reconciliation source {source:?} is stale: {age_ms}ms exceeds {max_age_ms}ms"
            ),
            Self::LocalApiStateDivergence {
                local_state,
                api_state,
                ..
            } => write!(
                formatter,
                "local state {local_state} diverges from api state {api_state}"
            ),
            Self::UnexpectedOpenOrders {
                state,
                open_orders_count,
                ..
            } => write!(
                formatter,
                "state {state} has unexpected open orders: {open_orders_count}"
            ),
            Self::MissingConfirmedPosition { state, .. } => {
                write!(formatter, "state {state} requires a confirmed position")
            }
            Self::UnexpectedConfirmedPosition {
                state,
                confirmed_position_units,
                ..
            } => write!(
                formatter,
                "state {state} has unexpected confirmed position: {confirmed_position_units}"
            ),
            Self::MissingAvailableBalance { .. } => {
                formatter.write_str("available balance source is missing")
            }
        }
    }
}

impl core::error::Error for ReconciliationError {}

pub fn reconcile_state(
    input: ReconciliationInput,
) -> Result<ReconciliationDecision, ReconciliationError> {
    ensure_state_source(input.local_state, input.max_source_age_ms)?;
    ensure_state_source(input.api_state, input.max_source_age_ms)?;
    ensure_state_source(input.websocket_state, input.max_source_age_ms)?;
    ensure_open_orders_source(input.open_orders, input.max_source_age_ms)?;
    ensure_position_source(input.position, input.max_source_age_ms)?;
    ensure_balance_source(input.balance, input.max_source_age_ms)?;

    let local_state = input.local_state.state.expect("source checked");
    let api_state = input.api_state.state.expect("source checked");
    let websocket_state = input.websocket_state.state.expect("source checked");
    let open_orders_count = input.open_orders.open_orders_count.expect("source checked");
    let confirmed_position_units = input
        .position
        .confirmed_position_units
        .expect("source checked");

    if local_state != api_state {
        return Err(ReconciliationError::LocalApiStateDivergence {
            local_state,
            api_state,
            action: ReconciliationFailureAction::MoveToLocked,
        });
    }

    ensure_open_orders_consistent(api_state, open_orders_count)?;
    ensure_position_consistent(api_state, confirmed_position_units)?;

    if websocket_state != api_state {
        return Ok(ReconciliationDecision::Revalidate {
            authoritative_state: api_state,
            reason: ReconciliationReason::WebSocketLagged,
        });
    }

    Ok(ReconciliationDecision::Continue {
        authoritative_state: api_state,
    })
}

fn ensure_state_source(
    snapshot: SourceStateSnapshot,
    max_age_ms: u64,
) -> Result<(), ReconciliationError> {
    if snapshot.state.is_none() {
        return Err(ReconciliationError::MissingSource {
            source: snapshot.source,
            action: ReconciliationFailureAction::MoveToError,
        });
    }

    ensure_fresh(snapshot.source, snapshot.age_ms, max_age_ms)
}

fn ensure_open_orders_source(
    snapshot: OpenOrdersSnapshot,
    max_age_ms: u64,
) -> Result<(), ReconciliationError> {
    if snapshot.open_orders_count.is_none() {
        return Err(ReconciliationError::MissingSource {
            source: ReconciliationSource::OpenOrders,
            action: ReconciliationFailureAction::MoveToError,
        });
    }

    ensure_fresh(
        ReconciliationSource::OpenOrders,
        snapshot.age_ms,
        max_age_ms,
    )
}

fn ensure_position_source(
    snapshot: PositionSnapshot,
    max_age_ms: u64,
) -> Result<(), ReconciliationError> {
    if snapshot.confirmed_position_units.is_none() {
        return Err(ReconciliationError::MissingSource {
            source: ReconciliationSource::Position,
            action: ReconciliationFailureAction::MoveToError,
        });
    }

    ensure_fresh(ReconciliationSource::Position, snapshot.age_ms, max_age_ms)
}

fn ensure_balance_source(
    snapshot: BalanceSnapshot,
    max_age_ms: u64,
) -> Result<(), ReconciliationError> {
    if snapshot.available_balance_units.is_none() {
        return Err(ReconciliationError::MissingAvailableBalance {
            action: ReconciliationFailureAction::MoveToError,
        });
    }

    ensure_fresh(ReconciliationSource::Balance, snapshot.age_ms, max_age_ms)
}

fn ensure_fresh(
    source: ReconciliationSource,
    age_ms: u64,
    max_age_ms: u64,
) -> Result<(), ReconciliationError> {
    if age_ms > max_age_ms {
        return Err(ReconciliationError::StaleSource {
            source,
            age_ms,
            max_age_ms,
            action: ReconciliationFailureAction::MoveToError,
        });
    }

    Ok(())
}

fn ensure_open_orders_consistent(
    state: BotState,
    open_orders_count: u32,
) -> Result<(), ReconciliationError> {
    let open_orders_allowed = matches!(
        state,
        BotState::Entering | BotState::InPosition | BotState::Exiting
    );

    if open_orders_count > 0 && !open_orders_allowed {
        return Err(ReconciliationError::UnexpectedOpenOrders {
            state,
            open_orders_count,
            action: ReconciliationFailureAction::MoveToLocked,
        });
    }

    Ok(())
}

fn ensure_position_consistent(
    state: BotState,
    confirmed_position_units: u64,
) -> Result<(), ReconciliationError> {
    let position_required = matches!(state, BotState::InPosition | BotState::Exiting);
    let position_allowed = matches!(
        state,
        BotState::Entering | BotState::InPosition | BotState::Exiting
    );

    if position_required && confirmed_position_units == 0 {
        return Err(ReconciliationError::MissingConfirmedPosition {
            state,
            action: ReconciliationFailureAction::MoveToLocked,
        });
    }

    if confirmed_position_units > 0 && !position_allowed {
        return Err(ReconciliationError::UnexpectedConfirmedPosition {
            state,
            confirmed_position_units,
            action: ReconciliationFailureAction::MoveToLocked,
        });
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input_with_state(state: BotState) -> ReconciliationInput {
        ReconciliationInput {
            local_state: SourceStateSnapshot {
                source: ReconciliationSource::LocalState,
                state: Some(state),
                age_ms: 10,
            },
            api_state: SourceStateSnapshot {
                source: ReconciliationSource::ApiState,
                state: Some(state),
                age_ms: 10,
            },
            websocket_state: SourceStateSnapshot {
                source: ReconciliationSource::WebSocketState,
                state: Some(state),
                age_ms: 10,
            },
            open_orders: OpenOrdersSnapshot {
                open_orders_count: Some(0),
                age_ms: 10,
            },
            position: PositionSnapshot {
                confirmed_position_units: Some(0),
                age_ms: 10,
            },
            balance: BalanceSnapshot {
                available_balance_units: Some(100_000_000),
                age_ms: 10,
            },
            max_source_age_ms: 100,
        }
    }

    #[test]
    fn accepts_consistent_ready_state() {
        let input = input_with_state(BotState::Ready);

        assert_eq!(
            reconcile_state(input),
            Ok(ReconciliationDecision::Continue {
                authoritative_state: BotState::Ready,
            })
        );
    }

    #[test]
    fn detects_local_api_divergence_as_critical() {
        let mut input = input_with_state(BotState::Ready);
        input.api_state.state = Some(BotState::Monitoring);

        let error = reconcile_state(input).unwrap_err();

        assert_eq!(
            error,
            ReconciliationError::LocalApiStateDivergence {
                local_state: BotState::Ready,
                api_state: BotState::Monitoring,
                action: ReconciliationFailureAction::MoveToLocked,
            }
        );
        assert!(error.requires_audit_log());
        assert_eq!(
            error.failure_action(),
            ReconciliationFailureAction::MoveToLocked
        );
    }

    #[test]
    fn revalidates_when_websocket_lags_api() {
        let mut input = input_with_state(BotState::Monitoring);
        input.websocket_state.state = Some(BotState::Ready);

        assert_eq!(
            reconcile_state(input),
            Ok(ReconciliationDecision::Revalidate {
                authoritative_state: BotState::Monitoring,
                reason: ReconciliationReason::WebSocketLagged,
            })
        );
    }

    #[test]
    fn detects_open_order_hanging_outside_operational_order_states() {
        let mut input = input_with_state(BotState::Ready);
        input.open_orders.open_orders_count = Some(1);

        assert_eq!(
            reconcile_state(input),
            Err(ReconciliationError::UnexpectedOpenOrders {
                state: BotState::Ready,
                open_orders_count: 1,
                action: ReconciliationFailureAction::MoveToLocked,
            })
        );
    }

    #[test]
    fn accepts_open_orders_while_entering() {
        let mut input = input_with_state(BotState::Entering);
        input.open_orders.open_orders_count = Some(1);

        assert_eq!(
            reconcile_state(input),
            Ok(ReconciliationDecision::Continue {
                authoritative_state: BotState::Entering,
            })
        );
    }

    #[test]
    fn detects_missing_position_while_in_position() {
        let input = input_with_state(BotState::InPosition);

        assert_eq!(
            reconcile_state(input),
            Err(ReconciliationError::MissingConfirmedPosition {
                state: BotState::InPosition,
                action: ReconciliationFailureAction::MoveToLocked,
            })
        );
    }

    #[test]
    fn detects_unexpected_position_while_ready() {
        let mut input = input_with_state(BotState::Ready);
        input.position.confirmed_position_units = Some(50);

        assert_eq!(
            reconcile_state(input),
            Err(ReconciliationError::UnexpectedConfirmedPosition {
                state: BotState::Ready,
                confirmed_position_units: 50,
                action: ReconciliationFailureAction::MoveToLocked,
            })
        );
    }

    #[test]
    fn rejects_stale_websocket_source() {
        let mut input = input_with_state(BotState::Ready);
        input.websocket_state.age_ms = 101;

        assert_eq!(
            reconcile_state(input),
            Err(ReconciliationError::StaleSource {
                source: ReconciliationSource::WebSocketState,
                age_ms: 101,
                max_age_ms: 100,
                action: ReconciliationFailureAction::MoveToError,
            })
        );
    }

    #[test]
    fn rejects_missing_balance_source() {
        let mut input = input_with_state(BotState::Ready);
        input.balance.available_balance_units = None;

        assert_eq!(
            reconcile_state(input),
            Err(ReconciliationError::MissingAvailableBalance {
                action: ReconciliationFailureAction::MoveToError,
            })
        );
    }
}
