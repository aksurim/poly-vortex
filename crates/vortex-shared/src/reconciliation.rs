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
pub struct RealPositionTrackingPolicy {
    pub max_source_age_ms: u64,
    pub allow_public_only_when_private_clob_blocked: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RealPositionTrackingInput {
    pub state: BotState,
    pub local_position_units: u64,
    pub public_position: PublicPositionSnapshot,
    pub confirmed_fills: ConfirmedFillsSnapshot,
    pub private_open_orders: PrivateOpenOrdersTrackingSnapshot,
    pub policy: RealPositionTrackingPolicy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PublicPositionSnapshot {
    pub available: bool,
    pub condition_id_present: bool,
    pub asset_id_present: bool,
    pub position_units: u64,
    pub age_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ConfirmedFillsSnapshot {
    pub available: bool,
    pub confirmed_fill_units: u64,
    pub delayed_fill_units: u64,
    pub failed_fill_units: u64,
    pub age_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PrivateOpenOrdersTrackingSnapshot {
    pub status: PrivateOpenOrdersTrackingStatus,
    pub open_remaining_units: Option<u64>,
    pub age_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrivateOpenOrdersTrackingStatus {
    Available,
    BlockedByAuth,
    TemporarilyUnavailable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PartialFillPolicy {
    pub max_position_units: u64,
    pub small_fill_threshold_units: u64,
    pub cancel_remaining_above_units: u64,
    pub cancel_remaining_on_timeout: bool,
    pub allow_public_only_when_private_clob_blocked: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PartialFillInput {
    pub state: BotState,
    pub side: PartialFillSide,
    pub original_order_units: u64,
    pub previous_position_units: u64,
    pub confirmed_fills: ConfirmedFillsSnapshot,
    pub private_open_orders: PrivateOpenOrdersTrackingSnapshot,
    pub timeout_observed: bool,
    pub policy: PartialFillPolicy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PartialFillSide {
    Buy,
    Sell,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PartialFillAction {
    NoFillKeepMonitoring,
    SmallPartialFillKeepMonitoring,
    RecalculateRiskAndKeepMonitoring,
    CancelRemainderAndReconcile,
    RevalidateDelayedFill,
    PublicOnlyPrivateClobBlocked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PartialFillDecision {
    pub action: PartialFillAction,
    pub recalculated_position_units: u64,
    pub filled_units: u64,
    pub remaining_order_units: u64,
    pub cancel_remaining_required: bool,
    pub requires_private_clob_revalidation: bool,
    pub target_state: BotState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PositionExitPolicy {
    pub enable_auto_exit: bool,
    pub max_latency_ms: u64,
    pub allow_public_only_when_private_clob_blocked: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PositionExitInput {
    pub state: BotState,
    pub mode: PositionExitMode,
    pub confirmed_position_units: u64,
    pub requested_exit_units: u64,
    pub market: PositionExitMarketSnapshot,
    pub observed_latency_ms: u64,
    pub private_open_orders: PrivateOpenOrdersTrackingSnapshot,
    pub policy: PositionExitPolicy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PositionExitMode {
    Total,
    Partial,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PositionExitMarketSnapshot {
    pub market_open: bool,
    pub accepting_orders: bool,
    pub token_id_present: bool,
    pub exit_price_available: bool,
    pub tick_size_available: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PositionExitAction {
    BuildLocalTotalExitPlan,
    BuildLocalPartialExitPlan,
    PublicOnlyPrivateClobBlocked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PositionExitPlan {
    pub action: PositionExitAction,
    pub exit_units: u64,
    pub remaining_position_units: u64,
    pub network_call_allowed: bool,
    pub requires_order_dry_run: bool,
    pub requires_post_send_revalidation: bool,
    pub requires_private_clob_revalidation: bool,
    pub target_state: BotState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReconciliationSource {
    LocalState,
    ApiState,
    WebSocketState,
    OpenOrders,
    Position,
    Balance,
    PublicDataApiPosition,
    PublicDataApiTrades,
    PrivateClobOpenOrders,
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
pub enum RealPositionTrackingAction {
    InSync,
    PartialFillReconciled,
    DelayedFillRevalidate,
    PublicOnlyPrivateClobBlocked,
    SourceTemporarilyUnavailable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RealPositionTrackingDecision {
    pub action: RealPositionTrackingAction,
    pub authoritative_position_units: u64,
    pub open_remaining_units: Option<u64>,
    pub requires_private_clob_revalidation: bool,
    pub target_state: BotState,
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
    LocalPublicPositionDivergence {
        local_position_units: u64,
        public_position_units: u64,
        action: ReconciliationFailureAction,
    },
    InvalidPositionTrackingPolicy {
        action: ReconciliationFailureAction,
    },
    MissingPositionIdentity {
        action: ReconciliationFailureAction,
    },
    InconsistentFillState {
        action: ReconciliationFailureAction,
    },
    InvalidPartialFillPolicy {
        action: ReconciliationFailureAction,
    },
    InvalidPartialFillState {
        action: ReconciliationFailureAction,
    },
    PartialFillRiskExceeded {
        recalculated_position_units: u64,
        max_position_units: u64,
        action: ReconciliationFailureAction,
    },
    InvalidPositionExitPolicy {
        action: ReconciliationFailureAction,
    },
    AutoExitDisabled {
        action: ReconciliationFailureAction,
    },
    InvalidPositionExitState {
        state: BotState,
        action: ReconciliationFailureAction,
    },
    InvalidPositionExitSize {
        action: ReconciliationFailureAction,
    },
    PositionExitMarketClosed {
        action: ReconciliationFailureAction,
    },
    PositionExitMarketNotAcceptingOrders {
        action: ReconciliationFailureAction,
    },
    MissingPositionExitToken {
        action: ReconciliationFailureAction,
    },
    MissingPositionExitPricing {
        action: ReconciliationFailureAction,
    },
    PositionExitLatencyExceeded {
        observed_latency_ms: u64,
        max_latency_ms: u64,
        action: ReconciliationFailureAction,
    },
    PrivateClobRequired {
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
            | Self::LocalPublicPositionDivergence { action, .. }
            | Self::InvalidPositionTrackingPolicy { action }
            | Self::MissingPositionIdentity { action }
            | Self::InconsistentFillState { action }
            | Self::InvalidPartialFillPolicy { action }
            | Self::InvalidPartialFillState { action }
            | Self::PartialFillRiskExceeded { action, .. }
            | Self::InvalidPositionExitPolicy { action }
            | Self::AutoExitDisabled { action }
            | Self::InvalidPositionExitState { action, .. }
            | Self::InvalidPositionExitSize { action }
            | Self::PositionExitMarketClosed { action }
            | Self::PositionExitMarketNotAcceptingOrders { action }
            | Self::MissingPositionExitToken { action }
            | Self::MissingPositionExitPricing { action }
            | Self::PositionExitLatencyExceeded { action, .. }
            | Self::PrivateClobRequired { action }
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
            Self::LocalPublicPositionDivergence {
                local_position_units,
                public_position_units,
                ..
            } => write!(
                formatter,
                "local position {local_position_units} diverges from public position {public_position_units}"
            ),
            Self::InvalidPositionTrackingPolicy { .. } => {
                formatter.write_str("real position tracking policy is invalid")
            }
            Self::MissingPositionIdentity { .. } => {
                formatter.write_str("real position tracking identity is missing")
            }
            Self::InconsistentFillState { .. } => {
                formatter.write_str("real position tracking fill state is inconsistent")
            }
            Self::InvalidPartialFillPolicy { .. } => {
                formatter.write_str("partial fill policy is invalid")
            }
            Self::InvalidPartialFillState { .. } => {
                formatter.write_str("partial fill state is invalid")
            }
            Self::PartialFillRiskExceeded {
                recalculated_position_units,
                max_position_units,
                ..
            } => write!(
                formatter,
                "partial fill recalculated position {recalculated_position_units} exceeds limit {max_position_units}"
            ),
            Self::InvalidPositionExitPolicy { .. } => {
                formatter.write_str("position exit policy is invalid")
            }
            Self::AutoExitDisabled { .. } => {
                formatter.write_str("position exit auto exit is disabled")
            }
            Self::InvalidPositionExitState { state, .. } => {
                write!(formatter, "position exit is blocked in state {state}")
            }
            Self::InvalidPositionExitSize { .. } => {
                formatter.write_str("position exit size is invalid")
            }
            Self::PositionExitMarketClosed { .. } => {
                formatter.write_str("position exit market is closed")
            }
            Self::PositionExitMarketNotAcceptingOrders { .. } => {
                formatter.write_str("position exit market is not accepting orders")
            }
            Self::MissingPositionExitToken { .. } => {
                formatter.write_str("position exit token is missing")
            }
            Self::MissingPositionExitPricing { .. } => {
                formatter.write_str("position exit pricing is missing")
            }
            Self::PositionExitLatencyExceeded {
                observed_latency_ms,
                max_latency_ms,
                ..
            } => write!(
                formatter,
                "position exit latency {observed_latency_ms}ms exceeds {max_latency_ms}ms"
            ),
            Self::PrivateClobRequired { .. } => {
                formatter.write_str("private CLOB open orders are required for position tracking")
            }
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

pub fn track_real_position(
    input: RealPositionTrackingInput,
) -> Result<RealPositionTrackingDecision, ReconciliationError> {
    if input.policy.max_source_age_ms == 0 {
        return Err(ReconciliationError::InvalidPositionTrackingPolicy {
            action: ReconciliationFailureAction::MoveToError,
        });
    }

    if !input.public_position.available {
        return Ok(RealPositionTrackingDecision {
            action: RealPositionTrackingAction::SourceTemporarilyUnavailable,
            authoritative_position_units: input.local_position_units,
            open_remaining_units: input.private_open_orders.open_remaining_units,
            requires_private_clob_revalidation: true,
            target_state: input.state,
        });
    }

    if !input.confirmed_fills.available {
        return Ok(RealPositionTrackingDecision {
            action: RealPositionTrackingAction::SourceTemporarilyUnavailable,
            authoritative_position_units: input.public_position.position_units,
            open_remaining_units: input.private_open_orders.open_remaining_units,
            requires_private_clob_revalidation: true,
            target_state: input.state,
        });
    }

    if !input.public_position.condition_id_present || !input.public_position.asset_id_present {
        return Err(ReconciliationError::MissingPositionIdentity {
            action: ReconciliationFailureAction::MoveToError,
        });
    }

    ensure_fresh(
        ReconciliationSource::PublicDataApiPosition,
        input.public_position.age_ms,
        input.policy.max_source_age_ms,
    )?;
    ensure_fresh(
        ReconciliationSource::PublicDataApiTrades,
        input.confirmed_fills.age_ms,
        input.policy.max_source_age_ms,
    )?;

    if input.confirmed_fills.failed_fill_units > input.confirmed_fills.confirmed_fill_units {
        return Err(ReconciliationError::InconsistentFillState {
            action: ReconciliationFailureAction::MoveToLocked,
        });
    }

    let requires_private_clob_revalidation = match input.private_open_orders.status {
        PrivateOpenOrdersTrackingStatus::Available => {
            ensure_private_open_orders_tracking_source(
                input.private_open_orders,
                input.policy.max_source_age_ms,
            )?;
            false
        }
        PrivateOpenOrdersTrackingStatus::BlockedByAuth
            if input.policy.allow_public_only_when_private_clob_blocked =>
        {
            true
        }
        PrivateOpenOrdersTrackingStatus::BlockedByAuth => {
            return Err(ReconciliationError::PrivateClobRequired {
                action: ReconciliationFailureAction::MoveToLocked,
            });
        }
        PrivateOpenOrdersTrackingStatus::TemporarilyUnavailable => {
            return Ok(RealPositionTrackingDecision {
                action: RealPositionTrackingAction::SourceTemporarilyUnavailable,
                authoritative_position_units: input.public_position.position_units,
                open_remaining_units: input.private_open_orders.open_remaining_units,
                requires_private_clob_revalidation: true,
                target_state: input.state,
            });
        }
    };

    ensure_position_consistent(input.state, input.public_position.position_units)?;

    if input.local_position_units != input.public_position.position_units {
        if input.confirmed_fills.delayed_fill_units > 0 {
            return Ok(RealPositionTrackingDecision {
                action: RealPositionTrackingAction::DelayedFillRevalidate,
                authoritative_position_units: input.public_position.position_units,
                open_remaining_units: input.private_open_orders.open_remaining_units,
                requires_private_clob_revalidation: true,
                target_state: input.state,
            });
        }

        return Err(ReconciliationError::LocalPublicPositionDivergence {
            local_position_units: input.local_position_units,
            public_position_units: input.public_position.position_units,
            action: ReconciliationFailureAction::MoveToLocked,
        });
    }

    let action = if requires_private_clob_revalidation {
        RealPositionTrackingAction::PublicOnlyPrivateClobBlocked
    } else if input.confirmed_fills.confirmed_fill_units > 0
        && input
            .private_open_orders
            .open_remaining_units
            .unwrap_or_default()
            > 0
    {
        RealPositionTrackingAction::PartialFillReconciled
    } else {
        RealPositionTrackingAction::InSync
    };

    Ok(RealPositionTrackingDecision {
        action,
        authoritative_position_units: input.public_position.position_units,
        open_remaining_units: input.private_open_orders.open_remaining_units,
        requires_private_clob_revalidation,
        target_state: input.state,
    })
}

pub fn handle_partial_fill(
    input: PartialFillInput,
) -> Result<PartialFillDecision, ReconciliationError> {
    if input.policy.max_position_units == 0
        || input.policy.small_fill_threshold_units > input.policy.cancel_remaining_above_units
    {
        return Err(ReconciliationError::InvalidPartialFillPolicy {
            action: ReconciliationFailureAction::MoveToError,
        });
    }

    if input.original_order_units == 0
        || input.confirmed_fills.confirmed_fill_units > input.original_order_units
        || input.confirmed_fills.failed_fill_units > input.confirmed_fills.confirmed_fill_units
    {
        return Err(ReconciliationError::InvalidPartialFillState {
            action: ReconciliationFailureAction::MoveToLocked,
        });
    }

    if !matches!(
        input.state,
        BotState::Entering | BotState::InPosition | BotState::Exiting
    ) {
        return Err(ReconciliationError::InvalidPartialFillState {
            action: ReconciliationFailureAction::MoveToLocked,
        });
    }

    let filled_units = input.confirmed_fills.confirmed_fill_units;
    let remaining_order_units = input.original_order_units.checked_sub(filled_units).ok_or(
        ReconciliationError::InvalidPartialFillState {
            action: ReconciliationFailureAction::MoveToLocked,
        },
    )?;
    let recalculated_position_units =
        recalculate_position_after_fill(input.side, input.previous_position_units, filled_units)?;

    if recalculated_position_units > input.policy.max_position_units {
        return Err(ReconciliationError::PartialFillRiskExceeded {
            recalculated_position_units,
            max_position_units: input.policy.max_position_units,
            action: ReconciliationFailureAction::MoveToLocked,
        });
    }

    let requires_private_clob_revalidation = match input.private_open_orders.status {
        PrivateOpenOrdersTrackingStatus::Available => false,
        PrivateOpenOrdersTrackingStatus::BlockedByAuth
            if input.policy.allow_public_only_when_private_clob_blocked =>
        {
            true
        }
        PrivateOpenOrdersTrackingStatus::BlockedByAuth => {
            return Err(ReconciliationError::PrivateClobRequired {
                action: ReconciliationFailureAction::MoveToLocked,
            });
        }
        PrivateOpenOrdersTrackingStatus::TemporarilyUnavailable => true,
    };

    if input.confirmed_fills.delayed_fill_units > 0 {
        return Ok(PartialFillDecision {
            action: PartialFillAction::RevalidateDelayedFill,
            recalculated_position_units,
            filled_units,
            remaining_order_units,
            cancel_remaining_required: false,
            requires_private_clob_revalidation: true,
            target_state: input.state,
        });
    }

    if filled_units == 0 {
        return Ok(PartialFillDecision {
            action: PartialFillAction::NoFillKeepMonitoring,
            recalculated_position_units,
            filled_units,
            remaining_order_units,
            cancel_remaining_required: false,
            requires_private_clob_revalidation,
            target_state: input.state,
        });
    }

    let cancel_remaining_required = remaining_order_units > 0
        && ((input.timeout_observed && input.policy.cancel_remaining_on_timeout)
            || filled_units > input.policy.cancel_remaining_above_units);

    let action = if requires_private_clob_revalidation {
        PartialFillAction::PublicOnlyPrivateClobBlocked
    } else if cancel_remaining_required {
        PartialFillAction::CancelRemainderAndReconcile
    } else if filled_units <= input.policy.small_fill_threshold_units {
        PartialFillAction::SmallPartialFillKeepMonitoring
    } else {
        PartialFillAction::RecalculateRiskAndKeepMonitoring
    };

    Ok(PartialFillDecision {
        action,
        recalculated_position_units,
        filled_units,
        remaining_order_units,
        cancel_remaining_required,
        requires_private_clob_revalidation,
        target_state: input.state,
    })
}

pub fn define_position_exit_plan(
    input: PositionExitInput,
) -> Result<PositionExitPlan, ReconciliationError> {
    if input.policy.max_latency_ms == 0 {
        return Err(ReconciliationError::InvalidPositionExitPolicy {
            action: ReconciliationFailureAction::MoveToError,
        });
    }

    if !input.policy.enable_auto_exit {
        return Err(ReconciliationError::AutoExitDisabled {
            action: ReconciliationFailureAction::MoveToLocked,
        });
    }

    if !matches!(input.state, BotState::InPosition | BotState::Exiting) {
        return Err(ReconciliationError::InvalidPositionExitState {
            state: input.state,
            action: ReconciliationFailureAction::MoveToLocked,
        });
    }

    if input.confirmed_position_units == 0 {
        return Err(ReconciliationError::MissingConfirmedPosition {
            state: input.state,
            action: ReconciliationFailureAction::MoveToLocked,
        });
    }

    if input.requested_exit_units == 0
        || input.requested_exit_units > input.confirmed_position_units
        || matches!(input.mode, PositionExitMode::Total)
            && input.requested_exit_units != input.confirmed_position_units
        || matches!(input.mode, PositionExitMode::Partial)
            && input.requested_exit_units == input.confirmed_position_units
    {
        return Err(ReconciliationError::InvalidPositionExitSize {
            action: ReconciliationFailureAction::MoveToLocked,
        });
    }

    if !input.market.market_open {
        return Err(ReconciliationError::PositionExitMarketClosed {
            action: ReconciliationFailureAction::MoveToLocked,
        });
    }

    if !input.market.accepting_orders {
        return Err(ReconciliationError::PositionExitMarketNotAcceptingOrders {
            action: ReconciliationFailureAction::MoveToLocked,
        });
    }

    if !input.market.token_id_present {
        return Err(ReconciliationError::MissingPositionExitToken {
            action: ReconciliationFailureAction::MoveToLocked,
        });
    }

    if !input.market.exit_price_available || !input.market.tick_size_available {
        return Err(ReconciliationError::MissingPositionExitPricing {
            action: ReconciliationFailureAction::MoveToLocked,
        });
    }

    if input.observed_latency_ms > input.policy.max_latency_ms {
        return Err(ReconciliationError::PositionExitLatencyExceeded {
            observed_latency_ms: input.observed_latency_ms,
            max_latency_ms: input.policy.max_latency_ms,
            action: ReconciliationFailureAction::MoveToLocked,
        });
    }

    let requires_private_clob_revalidation = match input.private_open_orders.status {
        PrivateOpenOrdersTrackingStatus::Available => false,
        PrivateOpenOrdersTrackingStatus::BlockedByAuth
            if input.policy.allow_public_only_when_private_clob_blocked =>
        {
            true
        }
        PrivateOpenOrdersTrackingStatus::BlockedByAuth => {
            return Err(ReconciliationError::PrivateClobRequired {
                action: ReconciliationFailureAction::MoveToLocked,
            });
        }
        PrivateOpenOrdersTrackingStatus::TemporarilyUnavailable => true,
    };

    let remaining_position_units = input
        .confirmed_position_units
        .checked_sub(input.requested_exit_units)
        .ok_or(ReconciliationError::InvalidPositionExitSize {
            action: ReconciliationFailureAction::MoveToLocked,
        })?;

    let action = if requires_private_clob_revalidation {
        PositionExitAction::PublicOnlyPrivateClobBlocked
    } else {
        match input.mode {
            PositionExitMode::Total => PositionExitAction::BuildLocalTotalExitPlan,
            PositionExitMode::Partial => PositionExitAction::BuildLocalPartialExitPlan,
        }
    };

    Ok(PositionExitPlan {
        action,
        exit_units: input.requested_exit_units,
        remaining_position_units,
        network_call_allowed: false,
        requires_order_dry_run: true,
        requires_post_send_revalidation: true,
        requires_private_clob_revalidation,
        target_state: BotState::Exiting,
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

fn recalculate_position_after_fill(
    side: PartialFillSide,
    previous_position_units: u64,
    filled_units: u64,
) -> Result<u64, ReconciliationError> {
    match side {
        PartialFillSide::Buy => previous_position_units.checked_add(filled_units).ok_or(
            ReconciliationError::InvalidPartialFillState {
                action: ReconciliationFailureAction::MoveToLocked,
            },
        ),
        PartialFillSide::Sell => previous_position_units.checked_sub(filled_units).ok_or(
            ReconciliationError::InvalidPartialFillState {
                action: ReconciliationFailureAction::MoveToLocked,
            },
        ),
    }
}

fn ensure_private_open_orders_tracking_source(
    snapshot: PrivateOpenOrdersTrackingSnapshot,
    max_age_ms: u64,
) -> Result<(), ReconciliationError> {
    if snapshot.open_remaining_units.is_none() {
        return Err(ReconciliationError::MissingSource {
            source: ReconciliationSource::PrivateClobOpenOrders,
            action: ReconciliationFailureAction::MoveToError,
        });
    }

    ensure_fresh(
        ReconciliationSource::PrivateClobOpenOrders,
        snapshot.age_ms,
        max_age_ms,
    )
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

    fn real_position_input() -> RealPositionTrackingInput {
        RealPositionTrackingInput {
            state: BotState::InPosition,
            local_position_units: 500,
            public_position: PublicPositionSnapshot {
                available: true,
                condition_id_present: true,
                asset_id_present: true,
                position_units: 500,
                age_ms: 10,
            },
            confirmed_fills: ConfirmedFillsSnapshot {
                available: true,
                confirmed_fill_units: 500,
                delayed_fill_units: 0,
                failed_fill_units: 0,
                age_ms: 10,
            },
            private_open_orders: PrivateOpenOrdersTrackingSnapshot {
                status: PrivateOpenOrdersTrackingStatus::Available,
                open_remaining_units: Some(0),
                age_ms: 10,
            },
            policy: RealPositionTrackingPolicy {
                max_source_age_ms: 100,
                allow_public_only_when_private_clob_blocked: true,
            },
        }
    }

    fn partial_fill_input() -> PartialFillInput {
        PartialFillInput {
            state: BotState::Entering,
            side: PartialFillSide::Buy,
            original_order_units: 1_000,
            previous_position_units: 0,
            confirmed_fills: ConfirmedFillsSnapshot {
                available: true,
                confirmed_fill_units: 100,
                delayed_fill_units: 0,
                failed_fill_units: 0,
                age_ms: 10,
            },
            private_open_orders: PrivateOpenOrdersTrackingSnapshot {
                status: PrivateOpenOrdersTrackingStatus::Available,
                open_remaining_units: Some(900),
                age_ms: 10,
            },
            timeout_observed: false,
            policy: PartialFillPolicy {
                max_position_units: 2_000,
                small_fill_threshold_units: 150,
                cancel_remaining_above_units: 500,
                cancel_remaining_on_timeout: true,
                allow_public_only_when_private_clob_blocked: true,
            },
        }
    }

    fn position_exit_input() -> PositionExitInput {
        PositionExitInput {
            state: BotState::InPosition,
            mode: PositionExitMode::Total,
            confirmed_position_units: 1_000,
            requested_exit_units: 1_000,
            market: PositionExitMarketSnapshot {
                market_open: true,
                accepting_orders: true,
                token_id_present: true,
                exit_price_available: true,
                tick_size_available: true,
            },
            observed_latency_ms: 25,
            private_open_orders: PrivateOpenOrdersTrackingSnapshot {
                status: PrivateOpenOrdersTrackingStatus::Available,
                open_remaining_units: Some(0),
                age_ms: 10,
            },
            policy: PositionExitPolicy {
                enable_auto_exit: true,
                max_latency_ms: 50,
                allow_public_only_when_private_clob_blocked: true,
            },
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

    #[test]
    fn tracks_real_position_when_public_and_private_sources_match() {
        let decision = track_real_position(real_position_input()).unwrap();

        assert_eq!(decision.action, RealPositionTrackingAction::InSync);
        assert_eq!(decision.authoritative_position_units, 500);
        assert_eq!(decision.open_remaining_units, Some(0));
        assert!(!decision.requires_private_clob_revalidation);
        assert_eq!(decision.target_state, BotState::InPosition);
    }

    #[test]
    fn tracks_partial_fill_with_open_remaining_orders() {
        let input = RealPositionTrackingInput {
            local_position_units: 400,
            public_position: PublicPositionSnapshot {
                position_units: 400,
                ..real_position_input().public_position
            },
            confirmed_fills: ConfirmedFillsSnapshot {
                confirmed_fill_units: 400,
                ..real_position_input().confirmed_fills
            },
            private_open_orders: PrivateOpenOrdersTrackingSnapshot {
                open_remaining_units: Some(600),
                ..real_position_input().private_open_orders
            },
            ..real_position_input()
        };

        let decision = track_real_position(input).unwrap();

        assert_eq!(
            decision.action,
            RealPositionTrackingAction::PartialFillReconciled
        );
        assert_eq!(decision.authoritative_position_units, 400);
        assert_eq!(decision.open_remaining_units, Some(600));
    }

    #[test]
    fn tracks_delayed_fill_as_revalidate_without_locking() {
        let input = RealPositionTrackingInput {
            local_position_units: 0,
            public_position: PublicPositionSnapshot {
                position_units: 250,
                ..real_position_input().public_position
            },
            confirmed_fills: ConfirmedFillsSnapshot {
                confirmed_fill_units: 250,
                delayed_fill_units: 250,
                ..real_position_input().confirmed_fills
            },
            ..real_position_input()
        };

        let decision = track_real_position(input).unwrap();

        assert_eq!(
            decision.action,
            RealPositionTrackingAction::DelayedFillRevalidate
        );
        assert_eq!(decision.authoritative_position_units, 250);
        assert!(decision.requires_private_clob_revalidation);
    }

    #[test]
    fn keeps_public_only_tracking_when_private_clob_is_auth_blocked() {
        let input = RealPositionTrackingInput {
            private_open_orders: PrivateOpenOrdersTrackingSnapshot {
                status: PrivateOpenOrdersTrackingStatus::BlockedByAuth,
                open_remaining_units: None,
                age_ms: 10,
            },
            ..real_position_input()
        };

        let decision = track_real_position(input).unwrap();

        assert_eq!(
            decision.action,
            RealPositionTrackingAction::PublicOnlyPrivateClobBlocked
        );
        assert!(decision.requires_private_clob_revalidation);
        assert_eq!(decision.target_state, BotState::InPosition);
    }

    #[test]
    fn rejects_private_clob_blocked_when_policy_requires_it() {
        let input = RealPositionTrackingInput {
            private_open_orders: PrivateOpenOrdersTrackingSnapshot {
                status: PrivateOpenOrdersTrackingStatus::BlockedByAuth,
                open_remaining_units: None,
                age_ms: 10,
            },
            policy: RealPositionTrackingPolicy {
                allow_public_only_when_private_clob_blocked: false,
                ..real_position_input().policy
            },
            ..real_position_input()
        };

        let error = track_real_position(input).unwrap_err();

        assert_eq!(
            error,
            ReconciliationError::PrivateClobRequired {
                action: ReconciliationFailureAction::MoveToLocked,
            }
        );
    }

    #[test]
    fn handles_temporarily_unavailable_public_position_api() {
        let input = RealPositionTrackingInput {
            public_position: PublicPositionSnapshot {
                available: false,
                position_units: 0,
                ..real_position_input().public_position
            },
            ..real_position_input()
        };

        let decision = track_real_position(input).unwrap();

        assert_eq!(
            decision.action,
            RealPositionTrackingAction::SourceTemporarilyUnavailable
        );
        assert_eq!(decision.authoritative_position_units, 500);
        assert!(decision.requires_private_clob_revalidation);
    }

    #[test]
    fn locks_on_critical_local_public_position_divergence() {
        let input = RealPositionTrackingInput {
            local_position_units: 100,
            public_position: PublicPositionSnapshot {
                position_units: 500,
                ..real_position_input().public_position
            },
            confirmed_fills: ConfirmedFillsSnapshot {
                confirmed_fill_units: 500,
                delayed_fill_units: 0,
                ..real_position_input().confirmed_fills
            },
            ..real_position_input()
        };

        let error = track_real_position(input).unwrap_err();

        assert_eq!(
            error,
            ReconciliationError::LocalPublicPositionDivergence {
                local_position_units: 100,
                public_position_units: 500,
                action: ReconciliationFailureAction::MoveToLocked,
            }
        );
        assert_eq!(
            error.failure_action(),
            ReconciliationFailureAction::MoveToLocked
        );
    }

    #[test]
    fn rejects_real_position_without_condition_or_asset_identity() {
        let input = RealPositionTrackingInput {
            public_position: PublicPositionSnapshot {
                condition_id_present: false,
                ..real_position_input().public_position
            },
            ..real_position_input()
        };

        let error = track_real_position(input).unwrap_err();

        assert_eq!(
            error,
            ReconciliationError::MissingPositionIdentity {
                action: ReconciliationFailureAction::MoveToError,
            }
        );
    }

    #[test]
    fn handles_small_partial_fill_by_recalculating_risk_and_monitoring() {
        let decision = handle_partial_fill(partial_fill_input()).unwrap();

        assert_eq!(
            decision.action,
            PartialFillAction::SmallPartialFillKeepMonitoring
        );
        assert_eq!(decision.recalculated_position_units, 100);
        assert_eq!(decision.filled_units, 100);
        assert_eq!(decision.remaining_order_units, 900);
        assert!(!decision.cancel_remaining_required);
        assert!(!decision.requires_private_clob_revalidation);
    }

    #[test]
    fn handles_large_partial_fill_by_requiring_cancel_remainder() {
        let input = PartialFillInput {
            confirmed_fills: ConfirmedFillsSnapshot {
                confirmed_fill_units: 600,
                ..partial_fill_input().confirmed_fills
            },
            private_open_orders: PrivateOpenOrdersTrackingSnapshot {
                open_remaining_units: Some(400),
                ..partial_fill_input().private_open_orders
            },
            ..partial_fill_input()
        };

        let decision = handle_partial_fill(input).unwrap();

        assert_eq!(
            decision.action,
            PartialFillAction::CancelRemainderAndReconcile
        );
        assert_eq!(decision.recalculated_position_units, 600);
        assert_eq!(decision.remaining_order_units, 400);
        assert!(decision.cancel_remaining_required);
    }

    #[test]
    fn handles_partial_fill_followed_by_timeout_as_cancel_remainder() {
        let input = PartialFillInput {
            timeout_observed: true,
            ..partial_fill_input()
        };

        let decision = handle_partial_fill(input).unwrap();

        assert_eq!(
            decision.action,
            PartialFillAction::CancelRemainderAndReconcile
        );
        assert_eq!(decision.remaining_order_units, 900);
        assert!(decision.cancel_remaining_required);
    }

    #[test]
    fn handles_delayed_partial_fill_as_revalidation() {
        let input = PartialFillInput {
            confirmed_fills: ConfirmedFillsSnapshot {
                delayed_fill_units: 100,
                ..partial_fill_input().confirmed_fills
            },
            ..partial_fill_input()
        };

        let decision = handle_partial_fill(input).unwrap();

        assert_eq!(decision.action, PartialFillAction::RevalidateDelayedFill);
        assert_eq!(decision.recalculated_position_units, 100);
        assert!(decision.requires_private_clob_revalidation);
        assert!(!decision.cancel_remaining_required);
    }

    #[test]
    fn blocks_partial_fill_when_recalculated_position_exceeds_risk_limit() {
        let input = PartialFillInput {
            previous_position_units: 1_950,
            policy: PartialFillPolicy {
                max_position_units: 2_000,
                ..partial_fill_input().policy
            },
            ..partial_fill_input()
        };

        let error = handle_partial_fill(input).unwrap_err();

        assert_eq!(
            error,
            ReconciliationError::PartialFillRiskExceeded {
                recalculated_position_units: 2_050,
                max_position_units: 2_000,
                action: ReconciliationFailureAction::MoveToLocked,
            }
        );
    }

    #[test]
    fn handles_private_clob_blocked_partial_fill_as_public_only() {
        let input = PartialFillInput {
            private_open_orders: PrivateOpenOrdersTrackingSnapshot {
                status: PrivateOpenOrdersTrackingStatus::BlockedByAuth,
                open_remaining_units: None,
                age_ms: 10,
            },
            ..partial_fill_input()
        };

        let decision = handle_partial_fill(input).unwrap();

        assert_eq!(
            decision.action,
            PartialFillAction::PublicOnlyPrivateClobBlocked
        );
        assert!(decision.requires_private_clob_revalidation);
        assert!(!decision.cancel_remaining_required);
    }

    #[test]
    fn rejects_partial_fill_state_when_fill_exceeds_order_size() {
        let input = PartialFillInput {
            confirmed_fills: ConfirmedFillsSnapshot {
                confirmed_fill_units: 1_001,
                ..partial_fill_input().confirmed_fills
            },
            ..partial_fill_input()
        };

        let error = handle_partial_fill(input).unwrap_err();

        assert_eq!(
            error,
            ReconciliationError::InvalidPartialFillState {
                action: ReconciliationFailureAction::MoveToLocked,
            }
        );
    }

    #[test]
    fn handles_sell_partial_fill_by_reducing_position() {
        let input = PartialFillInput {
            state: BotState::Exiting,
            side: PartialFillSide::Sell,
            previous_position_units: 800,
            confirmed_fills: ConfirmedFillsSnapshot {
                confirmed_fill_units: 300,
                ..partial_fill_input().confirmed_fills
            },
            private_open_orders: PrivateOpenOrdersTrackingSnapshot {
                open_remaining_units: Some(700),
                ..partial_fill_input().private_open_orders
            },
            ..partial_fill_input()
        };

        let decision = handle_partial_fill(input).unwrap();

        assert_eq!(decision.recalculated_position_units, 500);
        assert_eq!(decision.filled_units, 300);
        assert_eq!(decision.remaining_order_units, 700);
    }

    #[test]
    fn defines_total_position_exit_plan_without_network_call() {
        let plan = define_position_exit_plan(position_exit_input()).unwrap();

        assert_eq!(plan.action, PositionExitAction::BuildLocalTotalExitPlan);
        assert_eq!(plan.exit_units, 1_000);
        assert_eq!(plan.remaining_position_units, 0);
        assert!(!plan.network_call_allowed);
        assert!(plan.requires_order_dry_run);
        assert!(plan.requires_post_send_revalidation);
        assert!(!plan.requires_private_clob_revalidation);
        assert_eq!(plan.target_state, BotState::Exiting);
    }

    #[test]
    fn defines_partial_position_exit_plan_without_network_call() {
        let input = PositionExitInput {
            mode: PositionExitMode::Partial,
            requested_exit_units: 400,
            ..position_exit_input()
        };

        let plan = define_position_exit_plan(input).unwrap();

        assert_eq!(plan.action, PositionExitAction::BuildLocalPartialExitPlan);
        assert_eq!(plan.exit_units, 400);
        assert_eq!(plan.remaining_position_units, 600);
        assert!(!plan.network_call_allowed);
    }

    #[test]
    fn rejects_position_exit_when_market_is_closed() {
        let input = PositionExitInput {
            market: PositionExitMarketSnapshot {
                market_open: false,
                ..position_exit_input().market
            },
            ..position_exit_input()
        };

        let error = define_position_exit_plan(input).unwrap_err();

        assert_eq!(
            error,
            ReconciliationError::PositionExitMarketClosed {
                action: ReconciliationFailureAction::MoveToLocked,
            }
        );
    }

    #[test]
    fn rejects_position_exit_when_latency_is_above_limit() {
        let input = PositionExitInput {
            observed_latency_ms: 51,
            ..position_exit_input()
        };

        let error = define_position_exit_plan(input).unwrap_err();

        assert_eq!(
            error,
            ReconciliationError::PositionExitLatencyExceeded {
                observed_latency_ms: 51,
                max_latency_ms: 50,
                action: ReconciliationFailureAction::MoveToLocked,
            }
        );
    }

    #[test]
    fn rejects_position_exit_when_auto_exit_is_disabled() {
        let input = PositionExitInput {
            policy: PositionExitPolicy {
                enable_auto_exit: false,
                ..position_exit_input().policy
            },
            ..position_exit_input()
        };

        let error = define_position_exit_plan(input).unwrap_err();

        assert_eq!(
            error,
            ReconciliationError::AutoExitDisabled {
                action: ReconciliationFailureAction::MoveToLocked,
            }
        );
    }

    #[test]
    fn rejects_position_exit_without_confirmed_position() {
        let input = PositionExitInput {
            confirmed_position_units: 0,
            requested_exit_units: 0,
            ..position_exit_input()
        };

        let error = define_position_exit_plan(input).unwrap_err();

        assert_eq!(
            error,
            ReconciliationError::MissingConfirmedPosition {
                state: BotState::InPosition,
                action: ReconciliationFailureAction::MoveToLocked,
            }
        );
    }

    #[test]
    fn rejects_position_exit_outside_in_position_or_exiting_state() {
        let input = PositionExitInput {
            state: BotState::Monitoring,
            ..position_exit_input()
        };

        let error = define_position_exit_plan(input).unwrap_err();

        assert_eq!(
            error,
            ReconciliationError::InvalidPositionExitState {
                state: BotState::Monitoring,
                action: ReconciliationFailureAction::MoveToLocked,
            }
        );
    }

    #[test]
    fn blocks_real_position_exit_when_private_clob_is_required() {
        let input = PositionExitInput {
            private_open_orders: PrivateOpenOrdersTrackingSnapshot {
                status: PrivateOpenOrdersTrackingStatus::BlockedByAuth,
                open_remaining_units: None,
                age_ms: 10,
            },
            policy: PositionExitPolicy {
                allow_public_only_when_private_clob_blocked: false,
                ..position_exit_input().policy
            },
            ..position_exit_input()
        };

        let error = define_position_exit_plan(input).unwrap_err();

        assert_eq!(
            error,
            ReconciliationError::PrivateClobRequired {
                action: ReconciliationFailureAction::MoveToLocked,
            }
        );
    }

    #[test]
    fn keeps_position_exit_public_only_when_private_clob_is_blocked() {
        let input = PositionExitInput {
            private_open_orders: PrivateOpenOrdersTrackingSnapshot {
                status: PrivateOpenOrdersTrackingStatus::BlockedByAuth,
                open_remaining_units: None,
                age_ms: 10,
            },
            ..position_exit_input()
        };

        let plan = define_position_exit_plan(input).unwrap();

        assert_eq!(
            plan.action,
            PositionExitAction::PublicOnlyPrivateClobBlocked
        );
        assert!(!plan.network_call_allowed);
        assert!(plan.requires_private_clob_revalidation);
    }
}
