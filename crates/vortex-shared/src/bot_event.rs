use crate::bot_state::{transition_bot_state, BotState, StateTransitionError};
use core::fmt;
use core::str::FromStr;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BotEventKind {
    MarketDataReceived,
    SignalGenerated,
    OrderDryRunApproved,
    SimulatedOrderSubmitted,
    RealOrderSubmitted,
    PartialFillRecorded,
    FullFillRecorded,
    OrderCancelled,
    TimeoutElapsed,
    CriticalError,
    KillSwitchTriggered,
}

impl BotEventKind {
    pub const MARKET_DATA_RECEIVED: &'static str = "MARKET_DATA_RECEIVED";
    pub const SIGNAL_GENERATED: &'static str = "SIGNAL_GENERATED";
    pub const ORDER_DRY_RUN_APPROVED: &'static str = "ORDER_DRY_RUN_APPROVED";
    pub const SIMULATED_ORDER_SUBMITTED: &'static str = "SIMULATED_ORDER_SUBMITTED";
    pub const REAL_ORDER_SUBMITTED: &'static str = "REAL_ORDER_SUBMITTED";
    pub const PARTIAL_FILL_RECORDED: &'static str = "PARTIAL_FILL_RECORDED";
    pub const FULL_FILL_RECORDED: &'static str = "FULL_FILL_RECORDED";
    pub const ORDER_CANCELLED: &'static str = "ORDER_CANCELLED";
    pub const TIMEOUT_ELAPSED: &'static str = "TIMEOUT_ELAPSED";
    pub const CRITICAL_ERROR: &'static str = "CRITICAL_ERROR";
    pub const KILL_SWITCH_TRIGGERED: &'static str = "KILL_SWITCH_TRIGGERED";

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::MarketDataReceived => Self::MARKET_DATA_RECEIVED,
            Self::SignalGenerated => Self::SIGNAL_GENERATED,
            Self::OrderDryRunApproved => Self::ORDER_DRY_RUN_APPROVED,
            Self::SimulatedOrderSubmitted => Self::SIMULATED_ORDER_SUBMITTED,
            Self::RealOrderSubmitted => Self::REAL_ORDER_SUBMITTED,
            Self::PartialFillRecorded => Self::PARTIAL_FILL_RECORDED,
            Self::FullFillRecorded => Self::FULL_FILL_RECORDED,
            Self::OrderCancelled => Self::ORDER_CANCELLED,
            Self::TimeoutElapsed => Self::TIMEOUT_ELAPSED,
            Self::CriticalError => Self::CRITICAL_ERROR,
            Self::KillSwitchTriggered => Self::KILL_SWITCH_TRIGGERED,
        }
    }
}

impl fmt::Display for BotEventKind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

impl FromStr for BotEventKind {
    type Err = BotEventParseError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            Self::MARKET_DATA_RECEIVED => Ok(Self::MarketDataReceived),
            Self::SIGNAL_GENERATED => Ok(Self::SignalGenerated),
            Self::ORDER_DRY_RUN_APPROVED => Ok(Self::OrderDryRunApproved),
            Self::SIMULATED_ORDER_SUBMITTED => Ok(Self::SimulatedOrderSubmitted),
            Self::REAL_ORDER_SUBMITTED => Ok(Self::RealOrderSubmitted),
            Self::PARTIAL_FILL_RECORDED => Ok(Self::PartialFillRecorded),
            Self::FULL_FILL_RECORDED => Ok(Self::FullFillRecorded),
            Self::ORDER_CANCELLED => Ok(Self::OrderCancelled),
            Self::TIMEOUT_ELAPSED => Ok(Self::TimeoutElapsed),
            Self::CRITICAL_ERROR => Ok(Self::CriticalError),
            Self::KILL_SWITCH_TRIGGERED => Ok(Self::KillSwitchTriggered),
            "" => Err(BotEventParseError::Missing),
            _ => Err(BotEventParseError::Invalid),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BotEventParseError {
    Missing,
    Invalid,
}

impl fmt::Display for BotEventParseError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::Missing => "bot event kind is required",
            Self::Invalid => "bot event kind is not recognized",
        };

        formatter.write_str(message)
    }
}

impl core::error::Error for BotEventParseError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BotEventEnvelope {
    pub sequence: u64,
    pub kind: BotEventKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BotEventCursor {
    pub last_sequence: Option<u64>,
}

impl BotEventCursor {
    pub const EMPTY: Self = Self {
        last_sequence: None,
    };
}

impl Default for BotEventCursor {
    fn default() -> Self {
        Self::EMPTY
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BotEventEffect {
    NoStateChange,
    TransitionTo(BotState),
    RevalidateState,
    LockSystem,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BotEventRecoveryAction {
    RejectEvent,
    RevalidateState,
    LockSystem,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BotEventError {
    DuplicateEvent {
        sequence: u64,
        last_sequence: u64,
    },
    OutOfOrderEvent {
        sequence: u64,
        expected_sequence: u64,
    },
    EventNotAllowedInState {
        state: BotState,
        kind: BotEventKind,
        recovery: BotEventRecoveryAction,
    },
    InvalidStateTransition {
        source: StateTransitionError,
    },
}

impl BotEventError {
    pub const fn requires_audit_log(&self) -> bool {
        true
    }

    pub const fn recovery_action(&self) -> BotEventRecoveryAction {
        match self {
            Self::DuplicateEvent { .. } | Self::OutOfOrderEvent { .. } => {
                BotEventRecoveryAction::RejectEvent
            }
            Self::EventNotAllowedInState { recovery, .. } => *recovery,
            Self::InvalidStateTransition { .. } => BotEventRecoveryAction::LockSystem,
        }
    }
}

impl fmt::Display for BotEventError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicateEvent {
                sequence,
                last_sequence,
            } => write!(
                formatter,
                "duplicate bot event sequence {sequence}; last accepted sequence is {last_sequence}"
            ),
            Self::OutOfOrderEvent {
                sequence,
                expected_sequence,
            } => write!(
                formatter,
                "out-of-order bot event sequence {sequence}; expected {expected_sequence}"
            ),
            Self::EventNotAllowedInState { state, kind, .. } => {
                write!(
                    formatter,
                    "bot event {kind} is not allowed in state {state}"
                )
            }
            Self::InvalidStateTransition { source } => {
                write!(
                    formatter,
                    "bot event resolved to invalid transition: {source}"
                )
            }
        }
    }
}

impl core::error::Error for BotEventError {}

pub fn validate_event_sequence(
    cursor: BotEventCursor,
    event: BotEventEnvelope,
) -> Result<BotEventCursor, BotEventError> {
    match cursor.last_sequence {
        None => Ok(BotEventCursor {
            last_sequence: Some(event.sequence),
        }),
        Some(last_sequence) if event.sequence == last_sequence => {
            Err(BotEventError::DuplicateEvent {
                sequence: event.sequence,
                last_sequence,
            })
        }
        Some(last_sequence) if event.sequence < last_sequence => {
            Err(BotEventError::OutOfOrderEvent {
                sequence: event.sequence,
                expected_sequence: last_sequence + 1,
            })
        }
        Some(last_sequence) if event.sequence > last_sequence + 1 => {
            Err(BotEventError::OutOfOrderEvent {
                sequence: event.sequence,
                expected_sequence: last_sequence + 1,
            })
        }
        Some(_) => Ok(BotEventCursor {
            last_sequence: Some(event.sequence),
        }),
    }
}

pub fn resolve_bot_event_effect(
    state: BotState,
    kind: BotEventKind,
) -> Result<BotEventEffect, BotEventError> {
    let effect = match (state, kind) {
        (BotState::Ready, BotEventKind::MarketDataReceived) => {
            BotEventEffect::TransitionTo(BotState::Monitoring)
        }
        (BotState::Monitoring, BotEventKind::MarketDataReceived) => BotEventEffect::NoStateChange,
        (BotState::Monitoring, BotEventKind::SignalGenerated) => {
            BotEventEffect::TransitionTo(BotState::Entering)
        }
        (BotState::Entering, BotEventKind::OrderDryRunApproved) => BotEventEffect::NoStateChange,
        (
            BotState::Entering,
            BotEventKind::SimulatedOrderSubmitted | BotEventKind::RealOrderSubmitted,
        ) => BotEventEffect::TransitionTo(BotState::InPosition),
        (
            BotState::Entering | BotState::InPosition,
            BotEventKind::PartialFillRecorded | BotEventKind::FullFillRecorded,
        ) => BotEventEffect::TransitionTo(BotState::InPosition),
        (BotState::Exiting, BotEventKind::FullFillRecorded | BotEventKind::OrderCancelled) => {
            BotEventEffect::TransitionTo(BotState::Ready)
        }
        (
            BotState::Monitoring | BotState::Entering | BotState::InPosition | BotState::Exiting,
            BotEventKind::TimeoutElapsed,
        ) => BotEventEffect::TransitionTo(BotState::Error),
        (
            BotState::Init
            | BotState::Ready
            | BotState::Monitoring
            | BotState::Entering
            | BotState::InPosition
            | BotState::Exiting,
            BotEventKind::CriticalError,
        ) => BotEventEffect::TransitionTo(BotState::Error),
        (state, BotEventKind::KillSwitchTriggered) if state != BotState::Locked => {
            BotEventEffect::LockSystem
        }
        _ => {
            return Err(BotEventError::EventNotAllowedInState {
                state,
                kind,
                recovery: recovery_for_unexpected_event(kind),
            });
        }
    };

    validate_event_effect_transition(state, effect)?;
    Ok(effect)
}

fn validate_event_effect_transition(
    state: BotState,
    effect: BotEventEffect,
) -> Result<(), BotEventError> {
    match effect {
        BotEventEffect::NoStateChange | BotEventEffect::RevalidateState => Ok(()),
        BotEventEffect::LockSystem => transition_bot_state(state, BotState::Locked)
            .map(|_| ())
            .map_err(|source| BotEventError::InvalidStateTransition { source }),
        BotEventEffect::TransitionTo(next_state) => transition_bot_state(state, next_state)
            .map(|_| ())
            .map_err(|source| BotEventError::InvalidStateTransition { source }),
    }
}

const fn recovery_for_unexpected_event(kind: BotEventKind) -> BotEventRecoveryAction {
    match kind {
        BotEventKind::MarketDataReceived
        | BotEventKind::SignalGenerated
        | BotEventKind::OrderDryRunApproved => BotEventRecoveryAction::RejectEvent,
        BotEventKind::SimulatedOrderSubmitted
        | BotEventKind::RealOrderSubmitted
        | BotEventKind::PartialFillRecorded
        | BotEventKind::FullFillRecorded
        | BotEventKind::OrderCancelled
        | BotEventKind::TimeoutElapsed => BotEventRecoveryAction::RevalidateState,
        BotEventKind::CriticalError | BotEventKind::KillSwitchTriggered => {
            BotEventRecoveryAction::LockSystem
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_and_parses_canonical_event_kinds() {
        let cases = [
            (
                BotEventKind::MarketDataReceived,
                BotEventKind::MARKET_DATA_RECEIVED,
            ),
            (
                BotEventKind::SignalGenerated,
                BotEventKind::SIGNAL_GENERATED,
            ),
            (
                BotEventKind::OrderDryRunApproved,
                BotEventKind::ORDER_DRY_RUN_APPROVED,
            ),
            (
                BotEventKind::SimulatedOrderSubmitted,
                BotEventKind::SIMULATED_ORDER_SUBMITTED,
            ),
            (
                BotEventKind::RealOrderSubmitted,
                BotEventKind::REAL_ORDER_SUBMITTED,
            ),
            (
                BotEventKind::PartialFillRecorded,
                BotEventKind::PARTIAL_FILL_RECORDED,
            ),
            (
                BotEventKind::FullFillRecorded,
                BotEventKind::FULL_FILL_RECORDED,
            ),
            (BotEventKind::OrderCancelled, BotEventKind::ORDER_CANCELLED),
            (BotEventKind::TimeoutElapsed, BotEventKind::TIMEOUT_ELAPSED),
            (BotEventKind::CriticalError, BotEventKind::CRITICAL_ERROR),
            (
                BotEventKind::KillSwitchTriggered,
                BotEventKind::KILL_SWITCH_TRIGGERED,
            ),
        ];

        for (kind, canonical_name) in cases {
            assert_eq!(kind.as_str(), canonical_name);
            assert_eq!(kind.to_string(), canonical_name);
            assert_eq!(canonical_name.parse::<BotEventKind>(), Ok(kind));
        }
    }

    #[test]
    fn rejects_missing_or_unknown_event_kind_names() {
        assert_eq!("".parse::<BotEventKind>(), Err(BotEventParseError::Missing));
        assert_eq!(
            "UNKNOWN".parse::<BotEventKind>(),
            Err(BotEventParseError::Invalid)
        );
    }

    #[test]
    fn resolves_expected_event_effects() {
        let cases = [
            (
                BotState::Ready,
                BotEventKind::MarketDataReceived,
                BotEventEffect::TransitionTo(BotState::Monitoring),
            ),
            (
                BotState::Monitoring,
                BotEventKind::MarketDataReceived,
                BotEventEffect::NoStateChange,
            ),
            (
                BotState::Monitoring,
                BotEventKind::SignalGenerated,
                BotEventEffect::TransitionTo(BotState::Entering),
            ),
            (
                BotState::Entering,
                BotEventKind::OrderDryRunApproved,
                BotEventEffect::NoStateChange,
            ),
            (
                BotState::Entering,
                BotEventKind::SimulatedOrderSubmitted,
                BotEventEffect::TransitionTo(BotState::InPosition),
            ),
            (
                BotState::Entering,
                BotEventKind::RealOrderSubmitted,
                BotEventEffect::TransitionTo(BotState::InPosition),
            ),
            (
                BotState::Exiting,
                BotEventKind::OrderCancelled,
                BotEventEffect::TransitionTo(BotState::Ready),
            ),
            (
                BotState::InPosition,
                BotEventKind::TimeoutElapsed,
                BotEventEffect::TransitionTo(BotState::Error),
            ),
            (
                BotState::Monitoring,
                BotEventKind::KillSwitchTriggered,
                BotEventEffect::LockSystem,
            ),
        ];

        for (state, kind, effect) in cases {
            assert_eq!(resolve_bot_event_effect(state, kind), Ok(effect));
        }
    }

    #[test]
    fn rejects_events_in_wrong_state_with_explicit_recovery() {
        let error = resolve_bot_event_effect(BotState::Ready, BotEventKind::PartialFillRecorded)
            .unwrap_err();

        assert_eq!(
            error,
            BotEventError::EventNotAllowedInState {
                state: BotState::Ready,
                kind: BotEventKind::PartialFillRecorded,
                recovery: BotEventRecoveryAction::RevalidateState,
            }
        );
        assert!(error.requires_audit_log());
        assert_eq!(
            error.recovery_action(),
            BotEventRecoveryAction::RevalidateState
        );
    }

    #[test]
    fn rejects_signal_before_monitoring_as_unexpected_order() {
        assert_eq!(
            resolve_bot_event_effect(BotState::Ready, BotEventKind::SignalGenerated),
            Err(BotEventError::EventNotAllowedInState {
                state: BotState::Ready,
                kind: BotEventKind::SignalGenerated,
                recovery: BotEventRecoveryAction::RejectEvent,
            })
        );
    }

    #[test]
    fn rejects_duplicate_event_sequence() {
        let cursor = BotEventCursor {
            last_sequence: Some(10),
        };
        let event = BotEventEnvelope {
            sequence: 10,
            kind: BotEventKind::MarketDataReceived,
        };

        assert_eq!(
            validate_event_sequence(cursor, event),
            Err(BotEventError::DuplicateEvent {
                sequence: 10,
                last_sequence: 10,
            })
        );
    }

    #[test]
    fn rejects_out_of_order_event_sequence() {
        let cursor = BotEventCursor {
            last_sequence: Some(10),
        };
        let event = BotEventEnvelope {
            sequence: 12,
            kind: BotEventKind::MarketDataReceived,
        };

        assert_eq!(
            validate_event_sequence(cursor, event),
            Err(BotEventError::OutOfOrderEvent {
                sequence: 12,
                expected_sequence: 11,
            })
        );
    }

    #[test]
    fn accepts_first_and_next_event_sequence() {
        let first = BotEventEnvelope {
            sequence: 1,
            kind: BotEventKind::MarketDataReceived,
        };
        let second = BotEventEnvelope {
            sequence: 2,
            kind: BotEventKind::SignalGenerated,
        };

        let cursor = validate_event_sequence(BotEventCursor::EMPTY, first).unwrap();
        assert_eq!(cursor.last_sequence, Some(1));

        let cursor = validate_event_sequence(cursor, second).unwrap();
        assert_eq!(cursor.last_sequence, Some(2));
    }
}
