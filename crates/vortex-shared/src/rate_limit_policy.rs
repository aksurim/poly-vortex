use crate::bot_state::BotState;
use core::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RateLimitedEndpoint {
    GammaMarkets,
    DataPositions,
    DataTrades,
    ClobBook,
    ClobBooks,
    ClobPrice,
    ClobPrices,
    ClobMidpoint,
    ClobMidpoints,
    ClobPricesHistory,
    ClobTickSize,
    ClobLedgerOrder,
    ClobLedgerOrders,
    ClobDataOrders,
    ClobDataTrades,
    ClobPostOrder,
    ClobDeleteOrder,
    ClobPostOrders,
    ClobDeleteOrders,
    ClobCancelAll,
    ClobCancelMarketOrders,
    RelayerSubmit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RateLimitValidationLevel {
    PublicReadOnly,
    PrivateRealBlocked,
    MutableRealBlocked,
    RelayerBlocked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OfficialRateLimit {
    pub max_requests: u32,
    pub window_seconds: u32,
}

impl OfficialRateLimit {
    pub const fn requests_per_second_floor(self) -> u32 {
        self.max_requests / self.window_seconds
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EndpointRateLimitPolicy {
    pub endpoint: RateLimitedEndpoint,
    pub validation_level: RateLimitValidationLevel,
    pub official_burst_limit: OfficialRateLimit,
    pub official_sustained_limit: Option<OfficialRateLimit>,
    pub internal_max_requests: u32,
    pub internal_window_seconds: u32,
    pub max_concurrent_requests: u16,
    pub backoff_required_on_429: bool,
    pub network_call_allowed_by_current_phase: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RateLimitObservation {
    pub endpoint: RateLimitedEndpoint,
    pub observed_requests: u32,
    pub observed_window_seconds: u32,
    pub concurrent_requests: u16,
    pub http_status: Option<u16>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RateLimitAction {
    AllowWithinLocalLimit,
    ThrottleBeforeRequest,
    BackoffRequiredByRateLimit,
    BlockedByCurrentPhase,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RateLimitDecision {
    pub action: RateLimitAction,
    pub retry_allowed: bool,
    pub backoff_required: bool,
    pub exceeded_internal_limit: bool,
    pub exceeded_concurrency_limit: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RateLimitPolicyError {
    InvalidOfficialLimit,
    InvalidInternalLimit,
    InternalLimitExceedsOfficialLimit,
    EndpointMismatch,
    ObservationWindowMissing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RetryFailureKind {
    RateLimited429,
    Timeout,
    MatchingEngineRestart425,
    Server5xx,
    ExchangeUnavailable503,
    BadRequest4xx,
    Unauthorized401,
    NotFound404,
    MalformedResponse,
}

impl RetryFailureKind {
    pub const fn is_recoverable(self) -> bool {
        matches!(
            self,
            Self::RateLimited429
                | Self::Timeout
                | Self::MatchingEngineRestart425
                | Self::Server5xx
                | Self::ExchangeUnavailable503
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RetryPolicy {
    pub max_attempts: u8,
    pub initial_backoff_ms: u64,
    pub max_backoff_ms: u64,
    pub exponential_factor: u8,
    pub lock_on_malformed_response: bool,
}

impl RetryPolicy {
    pub const DEFAULT_SAFE: Self = Self {
        max_attempts: 3,
        initial_backoff_ms: 100,
        max_backoff_ms: 1_000,
        exponential_factor: 2,
        lock_on_malformed_response: true,
    };
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RetryObservation {
    pub failure: RetryFailureKind,
    pub attempts_already_used: u8,
    pub rate_limit_decision: Option<RateLimitDecision>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RetryAction {
    RetryAfterBackoff,
    DoNotRetry,
    ExhaustedMoveToSafeState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RetryDecision {
    pub action: RetryAction,
    pub retry_allowed: bool,
    pub backoff_ms: u64,
    pub next_attempt: u8,
    pub target_state_on_failure: BotState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RetryPolicyError {
    InvalidPolicy,
    RetryRequiresBackoff,
    ArithmeticOverflow,
}

impl RetryPolicyError {
    pub const fn blocks_retry(self) -> bool {
        true
    }
}

impl RateLimitPolicyError {
    pub const fn blocks_request(self) -> bool {
        true
    }
}

impl fmt::Display for RateLimitPolicyError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidOfficialLimit => formatter.write_str("official rate limit is invalid"),
            Self::InvalidInternalLimit => formatter.write_str("internal rate limit is invalid"),
            Self::InternalLimitExceedsOfficialLimit => {
                formatter.write_str("internal rate limit exceeds official limit")
            }
            Self::EndpointMismatch => {
                formatter.write_str("rate limit observation endpoint does not match policy")
            }
            Self::ObservationWindowMissing => {
                formatter.write_str("rate limit observation window is missing")
            }
        }
    }
}

impl core::error::Error for RateLimitPolicyError {}

impl fmt::Display for RetryPolicyError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPolicy => formatter.write_str("retry policy is invalid"),
            Self::RetryRequiresBackoff => {
                formatter.write_str("retry requires an active backoff decision")
            }
            Self::ArithmeticOverflow => formatter.write_str("retry backoff arithmetic overflow"),
        }
    }
}

impl core::error::Error for RetryPolicyError {}

pub fn define_endpoint_rate_limit(
    endpoint: RateLimitedEndpoint,
) -> Result<EndpointRateLimitPolicy, RateLimitPolicyError> {
    let policy = match endpoint {
        RateLimitedEndpoint::GammaMarkets => public(endpoint, 300, 10, 30, 10, 4),
        RateLimitedEndpoint::DataPositions => public(endpoint, 150, 10, 15, 10, 3),
        RateLimitedEndpoint::DataTrades => public(endpoint, 200, 10, 20, 10, 3),
        RateLimitedEndpoint::ClobBook => public(endpoint, 1_500, 10, 100, 10, 8),
        RateLimitedEndpoint::ClobBooks => public(endpoint, 500, 10, 40, 10, 4),
        RateLimitedEndpoint::ClobPrice => public(endpoint, 1_500, 10, 100, 10, 8),
        RateLimitedEndpoint::ClobPrices => public(endpoint, 500, 10, 40, 10, 4),
        RateLimitedEndpoint::ClobMidpoint => public(endpoint, 1_500, 10, 100, 10, 8),
        RateLimitedEndpoint::ClobMidpoints => public(endpoint, 500, 10, 40, 10, 4),
        RateLimitedEndpoint::ClobPricesHistory => public(endpoint, 1_000, 10, 50, 10, 4),
        RateLimitedEndpoint::ClobTickSize => public(endpoint, 200, 10, 20, 10, 2),
        RateLimitedEndpoint::ClobLedgerOrder => private(endpoint, 900, 10, 30, 10, 2),
        RateLimitedEndpoint::ClobLedgerOrders => private(endpoint, 900, 10, 30, 10, 2),
        RateLimitedEndpoint::ClobDataOrders => private(endpoint, 500, 10, 20, 10, 2),
        RateLimitedEndpoint::ClobDataTrades => private(endpoint, 500, 10, 20, 10, 2),
        RateLimitedEndpoint::ClobPostOrder => mutable(
            endpoint,
            OfficialRateLimit {
                max_requests: 3_500,
                window_seconds: 10,
            },
            Some(OfficialRateLimit {
                max_requests: 36_000,
                window_seconds: 600,
            }),
            10,
            10,
            1,
        ),
        RateLimitedEndpoint::ClobDeleteOrder => mutable(
            endpoint,
            OfficialRateLimit {
                max_requests: 3_000,
                window_seconds: 10,
            },
            Some(OfficialRateLimit {
                max_requests: 30_000,
                window_seconds: 600,
            }),
            10,
            10,
            1,
        ),
        RateLimitedEndpoint::ClobPostOrders => mutable(
            endpoint,
            OfficialRateLimit {
                max_requests: 1_000,
                window_seconds: 10,
            },
            Some(OfficialRateLimit {
                max_requests: 15_000,
                window_seconds: 600,
            }),
            5,
            10,
            1,
        ),
        RateLimitedEndpoint::ClobDeleteOrders => mutable(
            endpoint,
            OfficialRateLimit {
                max_requests: 1_000,
                window_seconds: 10,
            },
            Some(OfficialRateLimit {
                max_requests: 15_000,
                window_seconds: 600,
            }),
            5,
            10,
            1,
        ),
        RateLimitedEndpoint::ClobCancelAll => mutable(
            endpoint,
            OfficialRateLimit {
                max_requests: 250,
                window_seconds: 10,
            },
            Some(OfficialRateLimit {
                max_requests: 6_000,
                window_seconds: 600,
            }),
            2,
            10,
            1,
        ),
        RateLimitedEndpoint::ClobCancelMarketOrders => mutable(
            endpoint,
            OfficialRateLimit {
                max_requests: 1_000,
                window_seconds: 10,
            },
            Some(OfficialRateLimit {
                max_requests: 1_500,
                window_seconds: 600,
            }),
            2,
            10,
            1,
        ),
        RateLimitedEndpoint::RelayerSubmit => EndpointRateLimitPolicy {
            endpoint,
            validation_level: RateLimitValidationLevel::RelayerBlocked,
            official_burst_limit: OfficialRateLimit {
                max_requests: 25,
                window_seconds: 60,
            },
            official_sustained_limit: None,
            internal_max_requests: 1,
            internal_window_seconds: 60,
            max_concurrent_requests: 1,
            backoff_required_on_429: true,
            network_call_allowed_by_current_phase: false,
        },
    };

    validate_endpoint_rate_limit(policy)?;
    Ok(policy)
}

pub fn evaluate_rate_limit_observation(
    policy: EndpointRateLimitPolicy,
    observation: RateLimitObservation,
) -> Result<RateLimitDecision, RateLimitPolicyError> {
    validate_endpoint_rate_limit(policy)?;

    if policy.endpoint != observation.endpoint {
        return Err(RateLimitPolicyError::EndpointMismatch);
    }

    if observation.observed_window_seconds == 0 {
        return Err(RateLimitPolicyError::ObservationWindowMissing);
    }

    if !policy.network_call_allowed_by_current_phase {
        return Ok(RateLimitDecision {
            action: RateLimitAction::BlockedByCurrentPhase,
            retry_allowed: false,
            backoff_required: false,
            exceeded_internal_limit: false,
            exceeded_concurrency_limit: false,
        });
    }

    if observation.http_status == Some(429) {
        return Ok(RateLimitDecision {
            action: RateLimitAction::BackoffRequiredByRateLimit,
            retry_allowed: false,
            backoff_required: true,
            exceeded_internal_limit: true,
            exceeded_concurrency_limit: false,
        });
    }

    let exceeded_internal_limit = scaled_requests_exceed_limit(
        observation.observed_requests,
        observation.observed_window_seconds,
        policy.internal_max_requests,
        policy.internal_window_seconds,
    );
    let exceeded_concurrency_limit =
        observation.concurrent_requests > policy.max_concurrent_requests;

    if exceeded_internal_limit || exceeded_concurrency_limit {
        return Ok(RateLimitDecision {
            action: RateLimitAction::ThrottleBeforeRequest,
            retry_allowed: false,
            backoff_required: true,
            exceeded_internal_limit,
            exceeded_concurrency_limit,
        });
    }

    Ok(RateLimitDecision {
        action: RateLimitAction::AllowWithinLocalLimit,
        retry_allowed: false,
        backoff_required: false,
        exceeded_internal_limit: false,
        exceeded_concurrency_limit: false,
    })
}

pub fn validate_endpoint_rate_limit(
    policy: EndpointRateLimitPolicy,
) -> Result<(), RateLimitPolicyError> {
    if policy.official_burst_limit.max_requests == 0
        || policy.official_burst_limit.window_seconds == 0
    {
        return Err(RateLimitPolicyError::InvalidOfficialLimit);
    }

    if let Some(limit) = policy.official_sustained_limit {
        if limit.max_requests == 0 || limit.window_seconds == 0 {
            return Err(RateLimitPolicyError::InvalidOfficialLimit);
        }
    }

    if policy.internal_max_requests == 0
        || policy.internal_window_seconds == 0
        || policy.max_concurrent_requests == 0
    {
        return Err(RateLimitPolicyError::InvalidInternalLimit);
    }

    if scaled_requests_exceed_limit(
        policy.internal_max_requests,
        policy.internal_window_seconds,
        policy.official_burst_limit.max_requests,
        policy.official_burst_limit.window_seconds,
    ) {
        return Err(RateLimitPolicyError::InternalLimitExceedsOfficialLimit);
    }

    Ok(())
}

pub fn evaluate_retry_strategy(
    policy: RetryPolicy,
    observation: RetryObservation,
) -> Result<RetryDecision, RetryPolicyError> {
    validate_retry_policy(policy)?;

    if !observation.failure.is_recoverable() {
        return Ok(RetryDecision {
            action: non_recoverable_action(observation.failure),
            retry_allowed: false,
            backoff_ms: 0,
            next_attempt: observation.attempts_already_used,
            target_state_on_failure: target_state_for_non_recoverable(observation.failure, policy),
        });
    }

    if matches!(observation.failure, RetryFailureKind::RateLimited429) {
        let rate_limit_decision = observation
            .rate_limit_decision
            .ok_or(RetryPolicyError::RetryRequiresBackoff)?;

        if !rate_limit_decision.backoff_required {
            return Err(RetryPolicyError::RetryRequiresBackoff);
        }
    }

    if observation.attempts_already_used >= policy.max_attempts {
        return Ok(RetryDecision {
            action: RetryAction::ExhaustedMoveToSafeState,
            retry_allowed: false,
            backoff_ms: 0,
            next_attempt: observation.attempts_already_used,
            target_state_on_failure: BotState::Error,
        });
    }

    let backoff_ms = calculate_backoff_ms(policy, observation.attempts_already_used)?;
    let next_attempt = observation
        .attempts_already_used
        .checked_add(1)
        .ok_or(RetryPolicyError::ArithmeticOverflow)?;

    Ok(RetryDecision {
        action: RetryAction::RetryAfterBackoff,
        retry_allowed: true,
        backoff_ms,
        next_attempt,
        target_state_on_failure: BotState::Error,
    })
}

pub fn validate_retry_policy(policy: RetryPolicy) -> Result<(), RetryPolicyError> {
    if policy.max_attempts == 0
        || policy.initial_backoff_ms == 0
        || policy.max_backoff_ms == 0
        || policy.exponential_factor < 2
        || policy.initial_backoff_ms > policy.max_backoff_ms
    {
        return Err(RetryPolicyError::InvalidPolicy);
    }

    Ok(())
}

const fn public(
    endpoint: RateLimitedEndpoint,
    official_max_requests: u32,
    official_window_seconds: u32,
    internal_max_requests: u32,
    internal_window_seconds: u32,
    max_concurrent_requests: u16,
) -> EndpointRateLimitPolicy {
    EndpointRateLimitPolicy {
        endpoint,
        validation_level: RateLimitValidationLevel::PublicReadOnly,
        official_burst_limit: OfficialRateLimit {
            max_requests: official_max_requests,
            window_seconds: official_window_seconds,
        },
        official_sustained_limit: None,
        internal_max_requests,
        internal_window_seconds,
        max_concurrent_requests,
        backoff_required_on_429: true,
        network_call_allowed_by_current_phase: true,
    }
}

const fn private(
    endpoint: RateLimitedEndpoint,
    official_max_requests: u32,
    official_window_seconds: u32,
    internal_max_requests: u32,
    internal_window_seconds: u32,
    max_concurrent_requests: u16,
) -> EndpointRateLimitPolicy {
    EndpointRateLimitPolicy {
        endpoint,
        validation_level: RateLimitValidationLevel::PrivateRealBlocked,
        official_burst_limit: OfficialRateLimit {
            max_requests: official_max_requests,
            window_seconds: official_window_seconds,
        },
        official_sustained_limit: None,
        internal_max_requests,
        internal_window_seconds,
        max_concurrent_requests,
        backoff_required_on_429: true,
        network_call_allowed_by_current_phase: false,
    }
}

const fn mutable(
    endpoint: RateLimitedEndpoint,
    official_burst_limit: OfficialRateLimit,
    official_sustained_limit: Option<OfficialRateLimit>,
    internal_max_requests: u32,
    internal_window_seconds: u32,
    max_concurrent_requests: u16,
) -> EndpointRateLimitPolicy {
    EndpointRateLimitPolicy {
        endpoint,
        validation_level: RateLimitValidationLevel::MutableRealBlocked,
        official_burst_limit,
        official_sustained_limit,
        internal_max_requests,
        internal_window_seconds,
        max_concurrent_requests,
        backoff_required_on_429: true,
        network_call_allowed_by_current_phase: false,
    }
}

fn scaled_requests_exceed_limit(
    observed_requests: u32,
    observed_window_seconds: u32,
    max_requests: u32,
    limit_window_seconds: u32,
) -> bool {
    u128::from(observed_requests) * u128::from(limit_window_seconds)
        > u128::from(max_requests) * u128::from(observed_window_seconds)
}

fn calculate_backoff_ms(
    policy: RetryPolicy,
    attempts_already_used: u8,
) -> Result<u64, RetryPolicyError> {
    let mut backoff_ms = policy.initial_backoff_ms;

    for _ in 0..attempts_already_used {
        backoff_ms = backoff_ms
            .checked_mul(u64::from(policy.exponential_factor))
            .ok_or(RetryPolicyError::ArithmeticOverflow)?;

        if backoff_ms >= policy.max_backoff_ms {
            return Ok(policy.max_backoff_ms);
        }
    }

    Ok(backoff_ms)
}

const fn non_recoverable_action(failure: RetryFailureKind) -> RetryAction {
    match failure {
        RetryFailureKind::MalformedResponse => RetryAction::ExhaustedMoveToSafeState,
        _ => RetryAction::DoNotRetry,
    }
}

const fn target_state_for_non_recoverable(
    failure: RetryFailureKind,
    policy: RetryPolicy,
) -> BotState {
    match failure {
        RetryFailureKind::MalformedResponse if policy.lock_on_malformed_response => {
            BotState::Locked
        }
        RetryFailureKind::MalformedResponse => BotState::Error,
        RetryFailureKind::Unauthorized401 => BotState::Locked,
        _ => BotState::Error,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn observation(endpoint: RateLimitedEndpoint) -> RateLimitObservation {
        RateLimitObservation {
            endpoint,
            observed_requests: 5,
            observed_window_seconds: 10,
            concurrent_requests: 1,
            http_status: None,
        }
    }

    #[test]
    fn defines_public_clob_book_limit_conservatively() {
        let policy = define_endpoint_rate_limit(RateLimitedEndpoint::ClobBook).unwrap();

        assert_eq!(
            policy.validation_level,
            RateLimitValidationLevel::PublicReadOnly
        );
        assert_eq!(policy.official_burst_limit.max_requests, 1_500);
        assert_eq!(policy.official_burst_limit.window_seconds, 10);
        assert_eq!(policy.internal_max_requests, 100);
        assert!(policy.backoff_required_on_429);
        assert!(policy.network_call_allowed_by_current_phase);
    }

    #[test]
    fn defines_data_positions_limit_from_public_data_api() {
        let policy = define_endpoint_rate_limit(RateLimitedEndpoint::DataPositions).unwrap();

        assert_eq!(policy.official_burst_limit.max_requests, 150);
        assert_eq!(policy.internal_max_requests, 15);
        assert_eq!(policy.max_concurrent_requests, 3);
    }

    #[test]
    fn defines_private_clob_data_orders_as_blocked() {
        let policy = define_endpoint_rate_limit(RateLimitedEndpoint::ClobDataOrders).unwrap();

        assert_eq!(
            policy.validation_level,
            RateLimitValidationLevel::PrivateRealBlocked
        );
        assert_eq!(policy.official_burst_limit.max_requests, 500);
        assert!(!policy.network_call_allowed_by_current_phase);
    }

    #[test]
    fn defines_mutable_order_limits_as_blocked_with_sustained_limit() {
        let policy = define_endpoint_rate_limit(RateLimitedEndpoint::ClobPostOrder).unwrap();

        assert_eq!(
            policy.validation_level,
            RateLimitValidationLevel::MutableRealBlocked
        );
        assert_eq!(policy.official_burst_limit.max_requests, 3_500);
        assert_eq!(
            policy.official_sustained_limit,
            Some(OfficialRateLimit {
                max_requests: 36_000,
                window_seconds: 600,
            })
        );
        assert!(!policy.network_call_allowed_by_current_phase);
    }

    #[test]
    fn defines_relayer_submit_as_blocked_and_very_conservative() {
        let policy = define_endpoint_rate_limit(RateLimitedEndpoint::RelayerSubmit).unwrap();

        assert_eq!(
            policy.validation_level,
            RateLimitValidationLevel::RelayerBlocked
        );
        assert_eq!(policy.official_burst_limit.max_requests, 25);
        assert_eq!(policy.official_burst_limit.window_seconds, 60);
        assert_eq!(policy.internal_max_requests, 1);
        assert!(!policy.network_call_allowed_by_current_phase);
    }

    #[test]
    fn allows_public_observation_within_local_limit() {
        let policy = define_endpoint_rate_limit(RateLimitedEndpoint::ClobBook).unwrap();
        let decision = evaluate_rate_limit_observation(
            policy,
            RateLimitObservation {
                observed_requests: 50,
                ..observation(RateLimitedEndpoint::ClobBook)
            },
        )
        .unwrap();

        assert_eq!(decision.action, RateLimitAction::AllowWithinLocalLimit);
        assert!(!decision.backoff_required);
        assert!(!decision.retry_allowed);
    }

    #[test]
    fn throttles_public_burst_before_request() {
        let policy = define_endpoint_rate_limit(RateLimitedEndpoint::ClobBook).unwrap();
        let decision = evaluate_rate_limit_observation(
            policy,
            RateLimitObservation {
                observed_requests: 101,
                ..observation(RateLimitedEndpoint::ClobBook)
            },
        )
        .unwrap();

        assert_eq!(decision.action, RateLimitAction::ThrottleBeforeRequest);
        assert!(decision.backoff_required);
        assert!(decision.exceeded_internal_limit);
        assert!(!decision.retry_allowed);
    }

    #[test]
    fn throttles_concurrent_public_calls_before_request() {
        let policy = define_endpoint_rate_limit(RateLimitedEndpoint::DataPositions).unwrap();
        let decision = evaluate_rate_limit_observation(
            policy,
            RateLimitObservation {
                concurrent_requests: 4,
                ..observation(RateLimitedEndpoint::DataPositions)
            },
        )
        .unwrap();

        assert_eq!(decision.action, RateLimitAction::ThrottleBeforeRequest);
        assert!(decision.exceeded_concurrency_limit);
        assert!(decision.backoff_required);
    }

    #[test]
    fn maps_429_to_backoff_without_retry_strategy() {
        let policy = define_endpoint_rate_limit(RateLimitedEndpoint::ClobPrice).unwrap();
        let decision = evaluate_rate_limit_observation(
            policy,
            RateLimitObservation {
                http_status: Some(429),
                ..observation(RateLimitedEndpoint::ClobPrice)
            },
        )
        .unwrap();

        assert_eq!(decision.action, RateLimitAction::BackoffRequiredByRateLimit);
        assert!(decision.backoff_required);
        assert!(!decision.retry_allowed);
    }

    #[test]
    fn blocks_private_real_observation_by_current_phase() {
        let policy = define_endpoint_rate_limit(RateLimitedEndpoint::ClobDataOrders).unwrap();
        let decision = evaluate_rate_limit_observation(
            policy,
            observation(RateLimitedEndpoint::ClobDataOrders),
        )
        .unwrap();

        assert_eq!(decision.action, RateLimitAction::BlockedByCurrentPhase);
        assert!(!decision.retry_allowed);
        assert!(!decision.backoff_required);
    }

    #[test]
    fn blocks_mutable_real_observation_by_current_phase() {
        let policy = define_endpoint_rate_limit(RateLimitedEndpoint::ClobDeleteOrder).unwrap();
        let decision = evaluate_rate_limit_observation(
            policy,
            observation(RateLimitedEndpoint::ClobDeleteOrder),
        )
        .unwrap();

        assert_eq!(decision.action, RateLimitAction::BlockedByCurrentPhase);
        assert!(!decision.retry_allowed);
    }

    #[test]
    fn rejects_endpoint_mismatch() {
        let policy = define_endpoint_rate_limit(RateLimitedEndpoint::ClobBook).unwrap();
        let error =
            evaluate_rate_limit_observation(policy, observation(RateLimitedEndpoint::ClobPrice))
                .unwrap_err();

        assert_eq!(error, RateLimitPolicyError::EndpointMismatch);
        assert!(error.blocks_request());
    }

    #[test]
    fn rejects_invalid_manual_policy_exceeding_official_limit() {
        let policy = EndpointRateLimitPolicy {
            internal_max_requests: 2_000,
            internal_window_seconds: 10,
            ..define_endpoint_rate_limit(RateLimitedEndpoint::ClobBook).unwrap()
        };

        let error = validate_endpoint_rate_limit(policy).unwrap_err();

        assert_eq!(
            error,
            RateLimitPolicyError::InternalLimitExceedsOfficialLimit
        );
    }

    #[test]
    fn rejects_observation_without_window() {
        let policy = define_endpoint_rate_limit(RateLimitedEndpoint::ClobBook).unwrap();
        let error = evaluate_rate_limit_observation(
            policy,
            RateLimitObservation {
                observed_window_seconds: 0,
                ..observation(RateLimitedEndpoint::ClobBook)
            },
        )
        .unwrap_err();

        assert_eq!(error, RateLimitPolicyError::ObservationWindowMissing);
    }

    #[test]
    fn retries_429_only_with_backoff_decision() {
        let rate_limit_decision = RateLimitDecision {
            action: RateLimitAction::BackoffRequiredByRateLimit,
            retry_allowed: false,
            backoff_required: true,
            exceeded_internal_limit: true,
            exceeded_concurrency_limit: false,
        };
        let decision = evaluate_retry_strategy(
            RetryPolicy::DEFAULT_SAFE,
            RetryObservation {
                failure: RetryFailureKind::RateLimited429,
                attempts_already_used: 0,
                rate_limit_decision: Some(rate_limit_decision),
            },
        )
        .unwrap();

        assert_eq!(decision.action, RetryAction::RetryAfterBackoff);
        assert!(decision.retry_allowed);
        assert_eq!(decision.backoff_ms, 100);
        assert_eq!(decision.next_attempt, 1);
        assert_eq!(decision.target_state_on_failure, BotState::Error);
    }

    #[test]
    fn rejects_429_retry_without_backoff_decision() {
        let error = evaluate_retry_strategy(
            RetryPolicy::DEFAULT_SAFE,
            RetryObservation {
                failure: RetryFailureKind::RateLimited429,
                attempts_already_used: 0,
                rate_limit_decision: None,
            },
        )
        .unwrap_err();

        assert_eq!(error, RetryPolicyError::RetryRequiresBackoff);
        assert!(error.blocks_retry());
    }

    #[test]
    fn retries_timeout_with_exponential_backoff() {
        let decision = evaluate_retry_strategy(
            RetryPolicy::DEFAULT_SAFE,
            RetryObservation {
                failure: RetryFailureKind::Timeout,
                attempts_already_used: 2,
                rate_limit_decision: None,
            },
        )
        .unwrap();

        assert_eq!(decision.action, RetryAction::RetryAfterBackoff);
        assert_eq!(decision.backoff_ms, 400);
        assert_eq!(decision.next_attempt, 3);
    }

    #[test]
    fn retries_5xx_with_limited_backoff() {
        let decision = evaluate_retry_strategy(
            RetryPolicy::DEFAULT_SAFE,
            RetryObservation {
                failure: RetryFailureKind::Server5xx,
                attempts_already_used: 1,
                rate_limit_decision: None,
            },
        )
        .unwrap();

        assert!(decision.retry_allowed);
        assert_eq!(decision.backoff_ms, 200);
    }

    #[test]
    fn retries_425_matching_engine_restart() {
        let decision = evaluate_retry_strategy(
            RetryPolicy::DEFAULT_SAFE,
            RetryObservation {
                failure: RetryFailureKind::MatchingEngineRestart425,
                attempts_already_used: 0,
                rate_limit_decision: None,
            },
        )
        .unwrap();

        assert_eq!(decision.action, RetryAction::RetryAfterBackoff);
        assert!(decision.retry_allowed);
    }

    #[test]
    fn does_not_retry_definitive_4xx_errors() {
        for failure in [
            RetryFailureKind::BadRequest4xx,
            RetryFailureKind::NotFound404,
        ] {
            let decision = evaluate_retry_strategy(
                RetryPolicy::DEFAULT_SAFE,
                RetryObservation {
                    failure,
                    attempts_already_used: 0,
                    rate_limit_decision: None,
                },
            )
            .unwrap();

            assert_eq!(decision.action, RetryAction::DoNotRetry);
            assert!(!decision.retry_allowed);
            assert_eq!(decision.target_state_on_failure, BotState::Error);
        }
    }

    #[test]
    fn locks_on_unauthorized_without_retry() {
        let decision = evaluate_retry_strategy(
            RetryPolicy::DEFAULT_SAFE,
            RetryObservation {
                failure: RetryFailureKind::Unauthorized401,
                attempts_already_used: 0,
                rate_limit_decision: None,
            },
        )
        .unwrap();

        assert_eq!(decision.action, RetryAction::DoNotRetry);
        assert!(!decision.retry_allowed);
        assert_eq!(decision.target_state_on_failure, BotState::Locked);
    }

    #[test]
    fn locks_on_malformed_response_without_retry() {
        let decision = evaluate_retry_strategy(
            RetryPolicy::DEFAULT_SAFE,
            RetryObservation {
                failure: RetryFailureKind::MalformedResponse,
                attempts_already_used: 0,
                rate_limit_decision: None,
            },
        )
        .unwrap();

        assert_eq!(decision.action, RetryAction::ExhaustedMoveToSafeState);
        assert!(!decision.retry_allowed);
        assert_eq!(decision.target_state_on_failure, BotState::Locked);
    }

    #[test]
    fn exhausts_retry_attempts_into_safe_error_state() {
        let decision = evaluate_retry_strategy(
            RetryPolicy::DEFAULT_SAFE,
            RetryObservation {
                failure: RetryFailureKind::Timeout,
                attempts_already_used: 3,
                rate_limit_decision: None,
            },
        )
        .unwrap();

        assert_eq!(decision.action, RetryAction::ExhaustedMoveToSafeState);
        assert!(!decision.retry_allowed);
        assert_eq!(decision.backoff_ms, 0);
        assert_eq!(decision.target_state_on_failure, BotState::Error);
    }

    #[test]
    fn caps_retry_backoff_at_policy_maximum() {
        let decision = evaluate_retry_strategy(
            RetryPolicy {
                max_attempts: 6,
                initial_backoff_ms: 500,
                max_backoff_ms: 1_000,
                exponential_factor: 2,
                lock_on_malformed_response: true,
            },
            RetryObservation {
                failure: RetryFailureKind::Server5xx,
                attempts_already_used: 5,
                rate_limit_decision: None,
            },
        )
        .unwrap();

        assert_eq!(decision.backoff_ms, 1_000);
    }

    #[test]
    fn rejects_invalid_retry_policy() {
        let error = validate_retry_policy(RetryPolicy {
            max_attempts: 0,
            ..RetryPolicy::DEFAULT_SAFE
        })
        .unwrap_err();

        assert_eq!(error, RetryPolicyError::InvalidPolicy);
    }
}
