use crate::bot_state::BotState;
use core::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoadLatencyScenario {
    SingleBot,
    MultipleBots,
    SlowBot,
    MessageBurst,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InternalLoadLatencyPolicy {
    pub max_internal_latency_ms: u64,
    pub max_queue_depth: u32,
    pub max_bots: u32,
    pub max_messages_per_burst: u32,
}

impl InternalLoadLatencyPolicy {
    pub const DEFAULT_SAFE: Self = Self {
        max_internal_latency_ms: 50,
        max_queue_depth: 1_000,
        max_bots: 16,
        max_messages_per_burst: 5_000,
    };
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BotInternalLatencyObservation {
    pub bot_id_present: bool,
    pub internal_latency_ms: u64,
    pub queue_depth: u32,
    pub messages_processed: u32,
    pub state_before_measurement: BotState,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InternalLoadLatencyInput {
    pub scenario: LoadLatencyScenario,
    pub observations: Vec<BotInternalLatencyObservation>,
    pub policy: InternalLoadLatencyPolicy,
    pub burst_messages: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InternalLoadLatencyAction {
    Continue,
    DegradeToSafeState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InternalLoadLatencyReport {
    pub scenario: LoadLatencyScenario,
    pub action: InternalLoadLatencyAction,
    pub bots_observed: u32,
    pub max_observed_latency_ms: u64,
    pub max_observed_queue_depth: u32,
    pub messages_processed: u32,
    pub target_state: BotState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InternalLoadLatencyError {
    InvalidPolicy,
    MissingObservation,
    MissingBotId,
    TooManyBots {
        observed: u32,
        max_allowed: u32,
    },
    BurstTooLarge {
        observed: u32,
        max_allowed: u32,
    },
    LatencyExceeded {
        observed_ms: u64,
        max_allowed_ms: u64,
    },
    QueueDepthExceeded {
        observed: u32,
        max_allowed: u32,
    },
    ArithmeticOverflow,
}

impl InternalLoadLatencyError {
    pub const fn degrades_to_safe_state(self) -> bool {
        true
    }

    pub const fn target_state(self) -> BotState {
        match self {
            Self::InvalidPolicy
            | Self::MissingObservation
            | Self::MissingBotId
            | Self::ArithmeticOverflow => BotState::Error,
            Self::TooManyBots { .. }
            | Self::BurstTooLarge { .. }
            | Self::LatencyExceeded { .. }
            | Self::QueueDepthExceeded { .. } => BotState::Locked,
        }
    }
}

impl fmt::Display for InternalLoadLatencyError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPolicy => formatter.write_str("internal load latency policy is invalid"),
            Self::MissingObservation => {
                formatter.write_str("internal load latency observation is missing")
            }
            Self::MissingBotId => formatter.write_str("internal load latency bot id is missing"),
            Self::TooManyBots {
                observed,
                max_allowed,
            } => write!(
                formatter,
                "internal load latency observed {observed} bots and exceeds {max_allowed}"
            ),
            Self::BurstTooLarge {
                observed,
                max_allowed,
            } => write!(
                formatter,
                "internal load latency burst {observed} exceeds {max_allowed}"
            ),
            Self::LatencyExceeded {
                observed_ms,
                max_allowed_ms,
            } => write!(
                formatter,
                "internal load latency {observed_ms}ms exceeds {max_allowed_ms}ms"
            ),
            Self::QueueDepthExceeded {
                observed,
                max_allowed,
            } => write!(
                formatter,
                "internal load latency queue depth {observed} exceeds {max_allowed}"
            ),
            Self::ArithmeticOverflow => {
                formatter.write_str("internal load latency arithmetic overflow")
            }
        }
    }
}

impl core::error::Error for InternalLoadLatencyError {}

pub fn measure_internal_latency_under_load(
    input: InternalLoadLatencyInput,
) -> Result<InternalLoadLatencyReport, InternalLoadLatencyError> {
    validate_policy(input.policy)?;

    if input.observations.is_empty() {
        return Err(InternalLoadLatencyError::MissingObservation);
    }

    let bots_observed = u32::try_from(input.observations.len())
        .map_err(|_| InternalLoadLatencyError::ArithmeticOverflow)?;

    if bots_observed > input.policy.max_bots {
        return Err(InternalLoadLatencyError::TooManyBots {
            observed: bots_observed,
            max_allowed: input.policy.max_bots,
        });
    }

    if input.burst_messages > input.policy.max_messages_per_burst {
        return Err(InternalLoadLatencyError::BurstTooLarge {
            observed: input.burst_messages,
            max_allowed: input.policy.max_messages_per_burst,
        });
    }

    let mut max_observed_latency_ms = 0;
    let mut max_observed_queue_depth = 0;
    let mut messages_processed = 0u32;

    for observation in &input.observations {
        if !observation.bot_id_present {
            return Err(InternalLoadLatencyError::MissingBotId);
        }

        max_observed_latency_ms = max_observed_latency_ms.max(observation.internal_latency_ms);
        max_observed_queue_depth = max_observed_queue_depth.max(observation.queue_depth);
        messages_processed = messages_processed
            .checked_add(observation.messages_processed)
            .ok_or(InternalLoadLatencyError::ArithmeticOverflow)?;
    }

    if max_observed_latency_ms > input.policy.max_internal_latency_ms {
        return Err(InternalLoadLatencyError::LatencyExceeded {
            observed_ms: max_observed_latency_ms,
            max_allowed_ms: input.policy.max_internal_latency_ms,
        });
    }

    if max_observed_queue_depth > input.policy.max_queue_depth {
        return Err(InternalLoadLatencyError::QueueDepthExceeded {
            observed: max_observed_queue_depth,
            max_allowed: input.policy.max_queue_depth,
        });
    }

    Ok(InternalLoadLatencyReport {
        scenario: input.scenario,
        action: InternalLoadLatencyAction::Continue,
        bots_observed,
        max_observed_latency_ms,
        max_observed_queue_depth,
        messages_processed,
        target_state: BotState::Monitoring,
    })
}

fn validate_policy(policy: InternalLoadLatencyPolicy) -> Result<(), InternalLoadLatencyError> {
    if policy.max_internal_latency_ms == 0
        || policy.max_queue_depth == 0
        || policy.max_bots == 0
        || policy.max_messages_per_burst == 0
    {
        return Err(InternalLoadLatencyError::InvalidPolicy);
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{
        measure_internal_latency_under_load, BotInternalLatencyObservation,
        InternalLoadLatencyAction, InternalLoadLatencyError, InternalLoadLatencyInput,
        InternalLoadLatencyPolicy, LoadLatencyScenario,
    };
    use crate::bot_state::BotState;

    fn observation(latency_ms: u64) -> BotInternalLatencyObservation {
        BotInternalLatencyObservation {
            bot_id_present: true,
            internal_latency_ms: latency_ms,
            queue_depth: 25,
            messages_processed: 100,
            state_before_measurement: BotState::Monitoring,
        }
    }

    fn input_for(scenario: LoadLatencyScenario) -> InternalLoadLatencyInput {
        InternalLoadLatencyInput {
            scenario,
            observations: vec![observation(12)],
            policy: InternalLoadLatencyPolicy::DEFAULT_SAFE,
            burst_messages: 100,
        }
    }

    #[test]
    fn accepts_single_bot_latency_under_load() {
        let report =
            measure_internal_latency_under_load(input_for(LoadLatencyScenario::SingleBot)).unwrap();

        assert_eq!(report.action, InternalLoadLatencyAction::Continue);
        assert_eq!(report.bots_observed, 1);
        assert_eq!(report.max_observed_latency_ms, 12);
        assert_eq!(report.messages_processed, 100);
        assert_eq!(report.target_state, BotState::Monitoring);
    }

    #[test]
    fn accepts_multiple_bots_within_latency_baseline() {
        let report = measure_internal_latency_under_load(InternalLoadLatencyInput {
            scenario: LoadLatencyScenario::MultipleBots,
            observations: vec![observation(12), observation(18), observation(24)],
            burst_messages: 300,
            ..input_for(LoadLatencyScenario::MultipleBots)
        })
        .unwrap();

        assert_eq!(report.bots_observed, 3);
        assert_eq!(report.max_observed_latency_ms, 24);
        assert_eq!(report.messages_processed, 300);
    }

    #[test]
    fn locks_when_slow_bot_exceeds_latency_limit() {
        let error = measure_internal_latency_under_load(InternalLoadLatencyInput {
            scenario: LoadLatencyScenario::SlowBot,
            observations: vec![observation(12), observation(51)],
            ..input_for(LoadLatencyScenario::SlowBot)
        })
        .unwrap_err();

        assert_eq!(
            error,
            InternalLoadLatencyError::LatencyExceeded {
                observed_ms: 51,
                max_allowed_ms: 50,
            }
        );
        assert!(error.degrades_to_safe_state());
        assert_eq!(error.target_state(), BotState::Locked);
    }

    #[test]
    fn accepts_message_burst_within_limits() {
        let report = measure_internal_latency_under_load(InternalLoadLatencyInput {
            scenario: LoadLatencyScenario::MessageBurst,
            observations: vec![BotInternalLatencyObservation {
                queue_depth: 900,
                messages_processed: 4_000,
                ..observation(35)
            }],
            burst_messages: 4_000,
            ..input_for(LoadLatencyScenario::MessageBurst)
        })
        .unwrap();

        assert_eq!(report.max_observed_queue_depth, 900);
        assert_eq!(report.messages_processed, 4_000);
    }

    #[test]
    fn locks_when_burst_is_too_large() {
        let error = measure_internal_latency_under_load(InternalLoadLatencyInput {
            scenario: LoadLatencyScenario::MessageBurst,
            burst_messages: 5_001,
            ..input_for(LoadLatencyScenario::MessageBurst)
        })
        .unwrap_err();

        assert_eq!(
            error,
            InternalLoadLatencyError::BurstTooLarge {
                observed: 5_001,
                max_allowed: 5_000,
            }
        );
        assert_eq!(error.target_state(), BotState::Locked);
    }

    #[test]
    fn locks_when_queue_depth_exceeds_limit() {
        let error = measure_internal_latency_under_load(InternalLoadLatencyInput {
            observations: vec![BotInternalLatencyObservation {
                queue_depth: 1_001,
                ..observation(10)
            }],
            ..input_for(LoadLatencyScenario::MessageBurst)
        })
        .unwrap_err();

        assert_eq!(
            error,
            InternalLoadLatencyError::QueueDepthExceeded {
                observed: 1_001,
                max_allowed: 1_000,
            }
        );
    }

    #[test]
    fn rejects_missing_observation_as_error_state() {
        let error = measure_internal_latency_under_load(InternalLoadLatencyInput {
            observations: Vec::new(),
            ..input_for(LoadLatencyScenario::SingleBot)
        })
        .unwrap_err();

        assert_eq!(error, InternalLoadLatencyError::MissingObservation);
        assert_eq!(error.target_state(), BotState::Error);
    }

    #[test]
    fn rejects_missing_bot_id_as_error_state() {
        let error = measure_internal_latency_under_load(InternalLoadLatencyInput {
            observations: vec![BotInternalLatencyObservation {
                bot_id_present: false,
                ..observation(10)
            }],
            ..input_for(LoadLatencyScenario::SingleBot)
        })
        .unwrap_err();

        assert_eq!(error, InternalLoadLatencyError::MissingBotId);
        assert_eq!(error.target_state(), BotState::Error);
    }

    #[test]
    fn rejects_invalid_policy() {
        let error = measure_internal_latency_under_load(InternalLoadLatencyInput {
            policy: InternalLoadLatencyPolicy {
                max_internal_latency_ms: 0,
                ..InternalLoadLatencyPolicy::DEFAULT_SAFE
            },
            ..input_for(LoadLatencyScenario::SingleBot)
        })
        .unwrap_err();

        assert_eq!(error, InternalLoadLatencyError::InvalidPolicy);
    }
}
