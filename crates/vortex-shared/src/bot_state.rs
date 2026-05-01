use core::fmt;
use core::str::FromStr;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BotState {
    Init,
    Ready,
    Monitoring,
    Entering,
    InPosition,
    Exiting,
    Error,
    Locked,
}

impl BotState {
    pub const INIT: &'static str = "INIT";
    pub const READY: &'static str = "READY";
    pub const MONITORING: &'static str = "MONITORING";
    pub const ENTERING: &'static str = "ENTERING";
    pub const IN_POSITION: &'static str = "IN_POSITION";
    pub const EXITING: &'static str = "EXITING";
    pub const ERROR: &'static str = "ERROR";
    pub const LOCKED: &'static str = "LOCKED";

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Init => Self::INIT,
            Self::Ready => Self::READY,
            Self::Monitoring => Self::MONITORING,
            Self::Entering => Self::ENTERING,
            Self::InPosition => Self::IN_POSITION,
            Self::Exiting => Self::EXITING,
            Self::Error => Self::ERROR,
            Self::Locked => Self::LOCKED,
        }
    }

    pub const fn allows_transition_to(self, next: Self) -> bool {
        matches!(
            (self, next),
            (Self::Init, Self::Ready)
                | (Self::Init, Self::Error)
                | (Self::Init, Self::Locked)
                | (Self::Ready, Self::Monitoring)
                | (Self::Ready, Self::Error)
                | (Self::Ready, Self::Locked)
                | (Self::Monitoring, Self::Entering)
                | (Self::Monitoring, Self::Error)
                | (Self::Monitoring, Self::Locked)
                | (Self::Entering, Self::InPosition)
                | (Self::Entering, Self::Error)
                | (Self::Entering, Self::Locked)
                | (Self::InPosition, Self::Exiting)
                | (Self::InPosition, Self::Error)
                | (Self::InPosition, Self::Locked)
                | (Self::Exiting, Self::Ready)
                | (Self::Exiting, Self::Error)
                | (Self::Exiting, Self::Locked)
                | (Self::Error, Self::Locked)
        )
    }

    pub const fn controlled_block_state(self) -> Self {
        match self {
            Self::Locked => Self::Locked,
            _ => Self::Locked,
        }
    }
}

impl fmt::Display for BotState {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

impl FromStr for BotState {
    type Err = BotStateParseError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            Self::INIT => Ok(Self::Init),
            Self::READY => Ok(Self::Ready),
            Self::MONITORING => Ok(Self::Monitoring),
            Self::ENTERING => Ok(Self::Entering),
            Self::IN_POSITION => Ok(Self::InPosition),
            Self::EXITING => Ok(Self::Exiting),
            Self::ERROR => Ok(Self::Error),
            Self::LOCKED => Ok(Self::Locked),
            "" => Err(BotStateParseError::Missing),
            _ => Err(BotStateParseError::Invalid),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BotStateParseError {
    Missing,
    Invalid,
}

impl fmt::Display for BotStateParseError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::Missing => "bot state is required",
            Self::Invalid => {
                "bot state must be INIT, READY, MONITORING, ENTERING, IN_POSITION, EXITING, ERROR, or LOCKED"
            }
        };

        formatter.write_str(message)
    }
}

impl core::error::Error for BotStateParseError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CriticalAction {
    LoadConfiguration,
    StartMonitoring,
    EvaluateSignal,
    DryRunOrder,
    SubmitSimulatedOrder,
    TrackPosition,
    StartExit,
    RecordFailure,
    LockSystem,
}

impl CriticalAction {
    pub const fn is_allowed_in(self, state: BotState) -> bool {
        match self {
            Self::LoadConfiguration => matches!(state, BotState::Init),
            Self::StartMonitoring => matches!(state, BotState::Ready),
            Self::EvaluateSignal => matches!(state, BotState::Monitoring),
            Self::DryRunOrder | Self::SubmitSimulatedOrder => matches!(state, BotState::Entering),
            Self::TrackPosition => matches!(state, BotState::InPosition),
            Self::StartExit => matches!(state, BotState::InPosition | BotState::Exiting),
            Self::RecordFailure => !matches!(state, BotState::Locked),
            Self::LockSystem => true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StateTransitionError {
    RepeatedTransition {
        state: BotState,
    },
    InvalidTransition {
        from: BotState,
        to: BotState,
    },
    CriticalActionBlocked {
        state: BotState,
        action: CriticalAction,
    },
}

impl StateTransitionError {
    pub const fn controlled_block_state(&self) -> BotState {
        match self {
            Self::RepeatedTransition { state }
            | Self::InvalidTransition { from: state, .. }
            | Self::CriticalActionBlocked { state, .. } => state.controlled_block_state(),
        }
    }

    pub const fn requires_audit_log(&self) -> bool {
        true
    }
}

impl fmt::Display for StateTransitionError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::RepeatedTransition { state } => {
                write!(
                    formatter,
                    "repeated bot state transition is not allowed: {state}"
                )
            }
            Self::InvalidTransition { from, to } => {
                write!(
                    formatter,
                    "invalid bot state transition from {from} to {to}"
                )
            }
            Self::CriticalActionBlocked { state, action } => {
                write!(
                    formatter,
                    "critical action {action:?} is blocked in bot state {state}"
                )
            }
        }
    }
}

impl core::error::Error for StateTransitionError {}

pub fn transition_bot_state(
    current: BotState,
    next: BotState,
) -> Result<BotState, StateTransitionError> {
    if current == next {
        return Err(StateTransitionError::RepeatedTransition { state: current });
    }

    if !current.allows_transition_to(next) {
        return Err(StateTransitionError::InvalidTransition {
            from: current,
            to: next,
        });
    }

    Ok(next)
}

pub fn ensure_critical_action_allowed(
    state: BotState,
    action: CriticalAction,
) -> Result<(), StateTransitionError> {
    if action.is_allowed_in(state) {
        return Ok(());
    }

    Err(StateTransitionError::CriticalActionBlocked { state, action })
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL_STATES: [BotState; 8] = [
        BotState::Init,
        BotState::Ready,
        BotState::Monitoring,
        BotState::Entering,
        BotState::InPosition,
        BotState::Exiting,
        BotState::Error,
        BotState::Locked,
    ];

    #[test]
    fn renders_and_parses_canonical_states() {
        let cases = [
            (BotState::Init, BotState::INIT),
            (BotState::Ready, BotState::READY),
            (BotState::Monitoring, BotState::MONITORING),
            (BotState::Entering, BotState::ENTERING),
            (BotState::InPosition, BotState::IN_POSITION),
            (BotState::Exiting, BotState::EXITING),
            (BotState::Error, BotState::ERROR),
            (BotState::Locked, BotState::LOCKED),
        ];

        for (state, canonical_name) in cases {
            assert_eq!(state.as_str(), canonical_name);
            assert_eq!(state.to_string(), canonical_name);
            assert_eq!(canonical_name.parse::<BotState>(), Ok(state));
        }
    }

    #[test]
    fn rejects_missing_or_unknown_state_names() {
        assert_eq!("".parse::<BotState>(), Err(BotStateParseError::Missing));
        assert_eq!("STOP".parse::<BotState>(), Err(BotStateParseError::Invalid));
    }

    #[test]
    fn allows_required_valid_transitions() {
        let transitions = [
            (BotState::Init, BotState::Ready),
            (BotState::Ready, BotState::Monitoring),
            (BotState::Monitoring, BotState::Entering),
            (BotState::Entering, BotState::InPosition),
            (BotState::InPosition, BotState::Exiting),
            (BotState::Exiting, BotState::Ready),
            (BotState::Error, BotState::Locked),
        ];

        for (current, next) in transitions {
            assert_eq!(transition_bot_state(current, next), Ok(next));
        }
    }

    #[test]
    fn allows_fail_or_lock_from_non_terminal_operational_states() {
        for state in [
            BotState::Init,
            BotState::Ready,
            BotState::Monitoring,
            BotState::Entering,
            BotState::InPosition,
            BotState::Exiting,
        ] {
            assert_eq!(
                transition_bot_state(state, BotState::Error),
                Ok(BotState::Error)
            );
            assert_eq!(
                transition_bot_state(state, BotState::Locked),
                Ok(BotState::Locked)
            );
        }
    }

    #[test]
    fn rejects_invalid_transitions() {
        let cases = [
            (BotState::Init, BotState::Entering),
            (BotState::Ready, BotState::InPosition),
            (BotState::Monitoring, BotState::InPosition),
            (BotState::Entering, BotState::Exiting),
            (BotState::InPosition, BotState::Ready),
            (BotState::Locked, BotState::Ready),
        ];

        for (current, next) in cases {
            assert_eq!(
                transition_bot_state(current, next),
                Err(StateTransitionError::InvalidTransition {
                    from: current,
                    to: next,
                })
            );
        }
    }

    #[test]
    fn rejects_repeated_transitions() {
        for state in ALL_STATES {
            assert_eq!(
                transition_bot_state(state, state),
                Err(StateTransitionError::RepeatedTransition { state })
            );
        }
    }

    #[test]
    fn allows_critical_actions_only_in_expected_states() {
        let allowed_cases = [
            (BotState::Init, CriticalAction::LoadConfiguration),
            (BotState::Ready, CriticalAction::StartMonitoring),
            (BotState::Monitoring, CriticalAction::EvaluateSignal),
            (BotState::Entering, CriticalAction::DryRunOrder),
            (BotState::Entering, CriticalAction::SubmitSimulatedOrder),
            (BotState::InPosition, CriticalAction::TrackPosition),
            (BotState::InPosition, CriticalAction::StartExit),
            (BotState::Exiting, CriticalAction::StartExit),
        ];

        for (state, action) in allowed_cases {
            assert_eq!(ensure_critical_action_allowed(state, action), Ok(()));
        }
    }

    #[test]
    fn blocks_critical_actions_outside_expected_states() {
        let cases = [
            (BotState::Ready, CriticalAction::LoadConfiguration),
            (BotState::Init, CriticalAction::StartMonitoring),
            (BotState::Ready, CriticalAction::EvaluateSignal),
            (BotState::Monitoring, CriticalAction::DryRunOrder),
            (BotState::Ready, CriticalAction::SubmitSimulatedOrder),
            (BotState::Monitoring, CriticalAction::TrackPosition),
            (BotState::Ready, CriticalAction::StartExit),
            (BotState::Locked, CriticalAction::RecordFailure),
        ];

        for (state, action) in cases {
            assert_eq!(
                ensure_critical_action_allowed(state, action),
                Err(StateTransitionError::CriticalActionBlocked { state, action })
            );
        }
    }

    #[test]
    fn transition_errors_require_audit_and_resolve_to_controlled_block_state() {
        let error = transition_bot_state(BotState::Init, BotState::Entering).unwrap_err();

        assert!(error.requires_audit_log());
        assert_eq!(error.controlled_block_state(), BotState::Locked);
    }
}
