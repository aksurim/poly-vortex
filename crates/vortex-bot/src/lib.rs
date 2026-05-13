//! Autonomous bot orchestration crate.
//!
//! Boundary: coordinate one bot instance and enforce operational gates.
//! Domain calculations, risk rules, and execution protocol details belong to dedicated crates.

use core::fmt;
use decision_engine::{
    evaluate_entry_rule, EntryRuleError, EntryRuleInput, EntryRulePolicy, EntrySignalDirection,
};
use execution_engine::{
    build_unsigned_maker_post_only_order, classify_order_submission_observation,
    execute_order_dry_run, validate_post_send_order_state, AccountExecutionSnapshot,
    DryRunAuditSnapshot, DryRunFeatureFlags, DryRunLatencySnapshot, DryRunOperationalMode,
    DryRunRiskSnapshot, DryRunTimeoutSnapshot, MakerPostOnlyOrderError, MakerPostOnlyOrderRequest,
    MarketExecutionContext, OrderDryRunApproval, OrderDryRunError, OrderDryRunInput, OrderSide,
    OrderSubmissionDecision, OrderSubmissionGateError, OrderSubmissionObservation,
    OrderSubmissionRetryPolicy, OrderTimeInForce, PostSendOrderSnapshot, PostSendOrderStatus,
    PostSendPositionSnapshot, PostSendTradesSnapshot, PostSendValidationAction,
    PostSendValidationError, PostSendValidationInput, PostSendValidationPolicy,
    PostSendValidationResult,
};
use risk_engine::{evaluate_bot_risk_limits, BotRiskLimits, RiskLimitError, RiskSnapshot};
use vortex_shared::bot_state::BotState;
use vortex_shared::controlled_test_environment::{
    approve_controlled_test_environment, ControlledTestEnvironment, ControlledTestEnvironmentError,
};
use vortex_shared::feature_flags::FeatureFlags;
use vortex_shared::operational_mode::OperationalMode;
use vortex_shared::rate_limit_policy::{
    evaluate_retry_strategy, RateLimitAction, RateLimitDecision, RetryAction, RetryFailureKind,
    RetryObservation, RetryPolicy, RetryPolicyError,
};
use vortex_shared::reconciliation::{
    reconcile_state, BalanceSnapshot, OpenOrdersSnapshot, PositionSnapshot, ReconciliationDecision,
    ReconciliationError, ReconciliationFailureAction, ReconciliationInput, ReconciliationReason,
    ReconciliationSource, SourceStateSnapshot,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ControlledIntegrationFlowInput {
    pub environment: ControlledTestEnvironment,
    pub binance_ws_event_received: bool,
    pub vortex_core_broadcast_completed: bool,
    pub vortex_bot_event_received: bool,
    pub mocked_api_available: bool,
    pub entry_rule: EntryRuleInput,
    pub entry_policy: EntryRulePolicy,
    pub risk_snapshot: RiskSnapshot,
    pub risk_limits: BotRiskLimits,
    pub market: MarketExecutionContext,
    pub account: AccountExecutionSnapshot,
    pub order_size_scaled: u128,
    pub current_unix_seconds: u64,
    pub planned_timeout_ms: u64,
    pub max_timeout_ms: u64,
    pub audit_pre_execution_log_present: bool,
    pub audit_correlation_id_present: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ControlledIntegrationFlowApproval {
    pub signal_direction: EntrySignalDirection,
    pub dry_run: OrderDryRunApproval,
    pub simulated_order_ready: bool,
    pub real_send_attempted: bool,
    pub private_auth_used: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControlledIntegrationFlowError {
    EnvironmentRejected(ControlledTestEnvironmentError),
    WebSocketMockFailed,
    CoreBroadcastMissing,
    BotEventMissing,
    ApiMockUnavailable,
    NoEntrySignal(EntryRuleError),
    RiskRejected(RiskLimitError),
    OrderBuildRejected(MakerPostOnlyOrderError),
    DryRunRejected(OrderDryRunError),
    UnsafeRealSendAttempt,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControlledReconciliationFailureScenario {
    WebSocketDelayed,
    ApiStateInconsistent,
    HangingOpenOrder,
    PartialFill,
    MatchingEngineRestart,
    MissingApiSource,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ControlledReconciliationFailureInput {
    pub environment: ControlledTestEnvironment,
    pub scenario: ControlledReconciliationFailureScenario,
    pub retry_policy: RetryPolicy,
    pub submission_retry_policy: OrderSubmissionRetryPolicy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControlledReconciliationFailureAction {
    Continue,
    Revalidate,
    CancelPlanRequired,
    ReconcilePartialFill,
    RetryWithBackoff,
    Lock,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ControlledReconciliationFailureDecision {
    pub action: ControlledReconciliationFailureAction,
    pub target_state: BotState,
    pub assumes_ideal_state: bool,
    pub network_call_allowed: bool,
    pub real_order_allowed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControlledReconciliationFailureError {
    EnvironmentRejected(ControlledTestEnvironmentError),
    StateReconciliationFailed(ReconciliationError),
    PostSendValidationFailed(PostSendValidationError),
    SubmissionClassificationFailed(OrderSubmissionGateError),
    RetryRejected(RetryPolicyError),
    UnsafeRealActionAllowed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SimulatedOrderCycleScenario {
    FastResponse,
    SlowResponse,
    NoResponse,
    AmbiguousResponse,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SimulatedOrderCyclePolicy {
    pub max_total_cycle_ms: u64,
    pub max_order_build_ms: u64,
    pub max_dry_run_ms: u64,
    pub max_cancel_simulation_ms: u64,
    pub max_reconciliation_ms: u64,
    pub order_timeout_ms: u64,
}

impl SimulatedOrderCyclePolicy {
    pub const DEFAULT_SAFE: Self = Self {
        max_total_cycle_ms: 300,
        max_order_build_ms: 25,
        max_dry_run_ms: 50,
        max_cancel_simulation_ms: 50,
        max_reconciliation_ms: 100,
        order_timeout_ms: 300,
    };

    pub const fn validate(self) -> Result<(), SimulatedOrderCycleError> {
        if self.max_total_cycle_ms == 0
            || self.max_order_build_ms == 0
            || self.max_dry_run_ms == 0
            || self.max_cancel_simulation_ms == 0
            || self.max_reconciliation_ms == 0
            || self.order_timeout_ms == 0
        {
            return Err(SimulatedOrderCycleError::InvalidPolicy);
        }

        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SimulatedOrderCycleObservation {
    pub scenario: SimulatedOrderCycleScenario,
    pub order_build_ms: u64,
    pub dry_run_ms: u64,
    pub response_wait_ms: u64,
    pub cancel_simulation_ms: u64,
    pub reconciliation_ms: u64,
    pub order_built: bool,
    pub dry_run_approved: bool,
    pub timeout_evaluated: bool,
    pub simulated_cancel_completed: bool,
    pub reconciliation_completed: bool,
    pub response_was_ambiguous: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SimulatedOrderCycleInput {
    pub environment: ControlledTestEnvironment,
    pub policy: SimulatedOrderCyclePolicy,
    pub observation: SimulatedOrderCycleObservation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SimulatedOrderCycleAction {
    ApproveCycle,
    AbortOrder,
    RevalidateBeforeNextAction,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SimulatedOrderCycleReport {
    pub action: SimulatedOrderCycleAction,
    pub target_state: BotState,
    pub total_cycle_ms: u64,
    pub network_call_allowed: bool,
    pub real_order_allowed: bool,
    pub private_auth_allowed: bool,
    pub assumes_execution_success: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SimulatedOrderCycleError {
    EnvironmentRejected(ControlledTestEnvironmentError),
    InvalidPolicy,
    OrderBuildMissing,
    DryRunMissing,
    TimeoutNotEvaluated,
    SimulatedCancelMissing,
    ReconciliationMissing,
    OrderBuildTooSlow,
    DryRunTooSlow,
    CancelSimulationTooSlow,
    ReconciliationTooSlow,
    CycleDelayedAbortOrder,
    InconsistentAmbiguousResponse,
    UnsafeRealActionAllowed,
    Overflow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreFlightItem {
    Ntp,
    OperationalMode,
    FeatureFlags,
    Configuration,
    Secrets,
    RiskLimits,
    MarketOpen,
    TickSize,
    Fees,
    Balance,
    WebSocket,
    Api,
    Logs,
    ReadOnly,
    DryRun,
    KillSwitch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PreFlightChecklist {
    pub ntp_synchronized: bool,
    pub mode: OperationalMode,
    pub feature_flags: FeatureFlags,
    pub configuration_loaded: bool,
    pub secrets_available: bool,
    pub private_key_present: bool,
    pub clob_l2_credentials_present: bool,
    pub risk_limits_loaded: bool,
    pub market_open: bool,
    pub tick_size_valid: bool,
    pub fee_validated: bool,
    pub balance_snapshot_available: bool,
    pub websocket_ready: bool,
    pub api_ready: bool,
    pub logs_ready: bool,
    pub read_only_approved: bool,
    pub dry_run_approved: bool,
    pub kill_switch_ready: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PreFlightApproval {
    pub target_state: BotState,
    pub pilot_start_allowed: bool,
    pub live_trading_allowed: bool,
    pub real_order_allowed: bool,
    pub private_auth_allowed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreFlightError {
    MissingItem { item: PreFlightItem },
    InvalidItem { item: PreFlightItem },
    LiveTradingBlocked,
    UnsafeSecretMaterialPresent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SimulationPilotInput {
    pub pre_flight: PreFlightChecklist,
    pub flow: ControlledIntegrationFlowInput,
    pub order_cycle: SimulatedOrderCycleInput,
    pub logs_captured: bool,
    pub metrics_captured: bool,
    pub signals_evaluated: u32,
    pub risk_checks_completed: u32,
    pub simulated_executions_completed: u32,
    pub observed_divergences: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SimulationPilotReport {
    pub target_state: BotState,
    pub signals_evaluated: u32,
    pub risk_checks_completed: u32,
    pub simulated_executions_completed: u32,
    pub total_cycle_ms: u64,
    pub logs_captured: bool,
    pub metrics_captured: bool,
    pub real_order_attempted: bool,
    pub private_auth_used: bool,
    pub promotion_to_paper_trading_allowed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SimulationPilotError {
    PreFlightRejected(PreFlightError),
    InvalidMode,
    FlowRejected(ControlledIntegrationFlowError),
    OrderCycleRejected(SimulatedOrderCycleError),
    LogsMissing,
    MetricsMissing,
    NoSignalsEvaluated,
    RiskChecksMissing,
    SimulatedExecutionMissing,
    DivergenceDetected,
    UnsafeRealSurfaceDetected,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PaperTradingPilotInput {
    pub pre_flight: PreFlightChecklist,
    pub order_cycle: SimulatedOrderCycleInput,
    pub public_read_only_data_observed: bool,
    pub private_read_only_used: bool,
    pub authenticated_user_channel_used: bool,
    pub dry_run_completed: bool,
    pub dry_run_audit_written: bool,
    pub risk_checks_completed: u32,
    pub signals_from_read_only_data: u32,
    pub latency_within_policy: bool,
    pub reconciliation_completed: bool,
    pub real_order_attempted: bool,
    pub real_cancel_attempted: bool,
    pub observed_divergences: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PaperTradingPilotReport {
    pub target_state: BotState,
    pub public_read_only_data_observed: bool,
    pub dry_run_completed: bool,
    pub risk_checks_completed: u32,
    pub signals_from_read_only_data: u32,
    pub total_cycle_ms: u64,
    pub reconciliation_completed: bool,
    pub real_order_attempted: bool,
    pub real_cancel_attempted: bool,
    pub private_auth_used: bool,
    pub live_trading_evaluation_allowed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaperTradingPilotError {
    PreFlightRejected(PreFlightError),
    InvalidMode,
    PublicReadOnlyMissing,
    PrivateReadOnlyBlocked,
    AuthenticatedUserChannelBlocked,
    DryRunMissing,
    DryRunAuditMissing,
    RiskChecksMissing,
    NoReadOnlySignals,
    LatencyRejected,
    ReconciliationMissing,
    OrderCycleRejected(SimulatedOrderCycleError),
    RealOrderAttempted,
    RealCancelAttempted,
    DivergenceDetected,
    UnsafeRealSurfaceDetected,
}

impl ControlledIntegrationFlowError {
    pub const fn returns_safe_state(self) -> bool {
        true
    }
}

impl fmt::Display for ControlledIntegrationFlowError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EnvironmentRejected(error) => {
                write!(formatter, "controlled flow environment rejected: {error}")
            }
            Self::WebSocketMockFailed => {
                formatter.write_str("controlled flow WebSocket mock failed")
            }
            Self::CoreBroadcastMissing => {
                formatter.write_str("controlled flow core broadcast is missing")
            }
            Self::BotEventMissing => formatter.write_str("controlled flow bot event is missing"),
            Self::ApiMockUnavailable => {
                formatter.write_str("controlled flow API mock is unavailable")
            }
            Self::NoEntrySignal(error) => {
                write!(formatter, "controlled flow entry signal rejected: {error}")
            }
            Self::RiskRejected(error) => {
                write!(formatter, "controlled flow risk rejected: {error}")
            }
            Self::OrderBuildRejected(error) => {
                write!(formatter, "controlled flow order build rejected: {error}")
            }
            Self::DryRunRejected(error) => {
                write!(formatter, "controlled flow dry-run rejected: {error}")
            }
            Self::UnsafeRealSendAttempt => {
                formatter.write_str("controlled flow blocked unsafe real send attempt")
            }
        }
    }
}

impl core::error::Error for ControlledIntegrationFlowError {}

impl ControlledReconciliationFailureError {
    pub const fn returns_safe_state(self) -> bool {
        true
    }
}

impl fmt::Display for ControlledReconciliationFailureError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EnvironmentRejected(error) => {
                write!(
                    formatter,
                    "controlled reconciliation environment rejected: {error}"
                )
            }
            Self::StateReconciliationFailed(error) => {
                write!(formatter, "controlled reconciliation state failed: {error}")
            }
            Self::PostSendValidationFailed(error) => {
                write!(
                    formatter,
                    "controlled reconciliation post-send failed: {error}"
                )
            }
            Self::SubmissionClassificationFailed(error) => {
                write!(
                    formatter,
                    "controlled reconciliation submission classification failed: {error}"
                )
            }
            Self::RetryRejected(error) => {
                write!(
                    formatter,
                    "controlled reconciliation retry rejected: {error}"
                )
            }
            Self::UnsafeRealActionAllowed => {
                formatter.write_str("controlled reconciliation allowed unsafe real action")
            }
        }
    }
}

impl core::error::Error for ControlledReconciliationFailureError {}

impl SimulatedOrderCycleError {
    pub const fn returns_safe_state(self) -> bool {
        true
    }
}

impl fmt::Display for SimulatedOrderCycleError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EnvironmentRejected(error) => {
                write!(
                    formatter,
                    "simulated order cycle environment rejected: {error}"
                )
            }
            Self::InvalidPolicy => formatter.write_str("simulated order cycle policy is invalid"),
            Self::OrderBuildMissing => {
                formatter.write_str("simulated order cycle order build is missing")
            }
            Self::DryRunMissing => formatter.write_str("simulated order cycle dry-run is missing"),
            Self::TimeoutNotEvaluated => {
                formatter.write_str("simulated order cycle timeout was not evaluated")
            }
            Self::SimulatedCancelMissing => {
                formatter.write_str("simulated order cycle cancel simulation is missing")
            }
            Self::ReconciliationMissing => {
                formatter.write_str("simulated order cycle reconciliation is missing")
            }
            Self::OrderBuildTooSlow => {
                formatter.write_str("simulated order cycle order build is too slow")
            }
            Self::DryRunTooSlow => formatter.write_str("simulated order cycle dry-run is too slow"),
            Self::CancelSimulationTooSlow => {
                formatter.write_str("simulated order cycle cancel simulation is too slow")
            }
            Self::ReconciliationTooSlow => {
                formatter.write_str("simulated order cycle reconciliation is too slow")
            }
            Self::CycleDelayedAbortOrder => {
                formatter.write_str("simulated order cycle delayed and aborted")
            }
            Self::InconsistentAmbiguousResponse => {
                formatter.write_str("simulated order cycle ambiguous response is inconsistent")
            }
            Self::UnsafeRealActionAllowed => {
                formatter.write_str("simulated order cycle allowed unsafe real action")
            }
            Self::Overflow => formatter.write_str("simulated order cycle duration overflowed"),
        }
    }
}

impl core::error::Error for SimulatedOrderCycleError {}

impl PreFlightError {
    pub const fn target_state(self) -> BotState {
        match self {
            Self::MissingItem { .. }
            | Self::InvalidItem { .. }
            | Self::LiveTradingBlocked
            | Self::UnsafeSecretMaterialPresent => BotState::Locked,
        }
    }

    pub const fn blocks_pilot_start(self) -> bool {
        true
    }
}

impl fmt::Display for PreFlightError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingItem { item } => {
                write!(formatter, "pre-flight item {item:?} is missing")
            }
            Self::InvalidItem { item } => {
                write!(formatter, "pre-flight item {item:?} is invalid")
            }
            Self::LiveTradingBlocked => formatter.write_str("pre-flight blocks LIVE_TRADING"),
            Self::UnsafeSecretMaterialPresent => {
                formatter.write_str("pre-flight found unsafe private secret material")
            }
        }
    }
}

impl core::error::Error for PreFlightError {}

impl SimulationPilotError {
    pub const fn target_state(self) -> BotState {
        match self {
            Self::PreFlightRejected(_)
            | Self::InvalidMode
            | Self::FlowRejected(_)
            | Self::OrderCycleRejected(_)
            | Self::LogsMissing
            | Self::MetricsMissing
            | Self::NoSignalsEvaluated
            | Self::RiskChecksMissing
            | Self::SimulatedExecutionMissing
            | Self::DivergenceDetected
            | Self::UnsafeRealSurfaceDetected => BotState::Locked,
        }
    }

    pub const fn blocks_paper_trading_promotion(self) -> bool {
        true
    }
}

impl fmt::Display for SimulationPilotError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::PreFlightRejected(error) => {
                write!(formatter, "simulation pilot pre-flight rejected: {error}")
            }
            Self::InvalidMode => formatter.write_str("simulation pilot requires SIMULATION mode"),
            Self::FlowRejected(error) => {
                write!(formatter, "simulation pilot flow rejected: {error}")
            }
            Self::OrderCycleRejected(error) => {
                write!(formatter, "simulation pilot order cycle rejected: {error}")
            }
            Self::LogsMissing => formatter.write_str("simulation pilot logs are missing"),
            Self::MetricsMissing => formatter.write_str("simulation pilot metrics are missing"),
            Self::NoSignalsEvaluated => {
                formatter.write_str("simulation pilot evaluated no signals")
            }
            Self::RiskChecksMissing => {
                formatter.write_str("simulation pilot completed no risk checks")
            }
            Self::SimulatedExecutionMissing => {
                formatter.write_str("simulation pilot completed no simulated execution")
            }
            Self::DivergenceDetected => {
                formatter.write_str("simulation pilot detected operational divergence")
            }
            Self::UnsafeRealSurfaceDetected => {
                formatter.write_str("simulation pilot detected unsafe real surface")
            }
        }
    }
}

impl core::error::Error for SimulationPilotError {}

impl PaperTradingPilotError {
    pub const fn target_state(self) -> BotState {
        match self {
            Self::PreFlightRejected(_)
            | Self::InvalidMode
            | Self::PublicReadOnlyMissing
            | Self::PrivateReadOnlyBlocked
            | Self::AuthenticatedUserChannelBlocked
            | Self::DryRunMissing
            | Self::DryRunAuditMissing
            | Self::RiskChecksMissing
            | Self::NoReadOnlySignals
            | Self::LatencyRejected
            | Self::ReconciliationMissing
            | Self::OrderCycleRejected(_)
            | Self::RealOrderAttempted
            | Self::RealCancelAttempted
            | Self::DivergenceDetected
            | Self::UnsafeRealSurfaceDetected => BotState::Locked,
        }
    }

    pub const fn blocks_live_trading_evaluation(self) -> bool {
        true
    }
}

impl fmt::Display for PaperTradingPilotError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::PreFlightRejected(error) => {
                write!(
                    formatter,
                    "paper trading pilot pre-flight rejected: {error}"
                )
            }
            Self::InvalidMode => {
                formatter.write_str("paper trading pilot requires PAPER_TRADING mode")
            }
            Self::PublicReadOnlyMissing => {
                formatter.write_str("paper trading pilot public read-only data is missing")
            }
            Self::PrivateReadOnlyBlocked => {
                formatter.write_str("paper trading pilot private read-only is blocked")
            }
            Self::AuthenticatedUserChannelBlocked => {
                formatter.write_str("paper trading pilot authenticated user channel is blocked")
            }
            Self::DryRunMissing => formatter.write_str("paper trading pilot dry-run is missing"),
            Self::DryRunAuditMissing => {
                formatter.write_str("paper trading pilot dry-run audit is missing")
            }
            Self::RiskChecksMissing => {
                formatter.write_str("paper trading pilot completed no risk checks")
            }
            Self::NoReadOnlySignals => {
                formatter.write_str("paper trading pilot produced no read-only signals")
            }
            Self::LatencyRejected => {
                formatter.write_str("paper trading pilot latency exceeded policy")
            }
            Self::ReconciliationMissing => {
                formatter.write_str("paper trading pilot reconciliation is missing")
            }
            Self::OrderCycleRejected(error) => {
                write!(
                    formatter,
                    "paper trading pilot order cycle rejected: {error}"
                )
            }
            Self::RealOrderAttempted => {
                formatter.write_str("paper trading pilot attempted real order")
            }
            Self::RealCancelAttempted => {
                formatter.write_str("paper trading pilot attempted real cancel")
            }
            Self::DivergenceDetected => {
                formatter.write_str("paper trading pilot detected operational divergence")
            }
            Self::UnsafeRealSurfaceDetected => {
                formatter.write_str("paper trading pilot detected unsafe real surface")
            }
        }
    }
}

impl core::error::Error for PaperTradingPilotError {}

pub fn test_controlled_integration_flow_without_real_send(
    input: ControlledIntegrationFlowInput,
) -> Result<ControlledIntegrationFlowApproval, ControlledIntegrationFlowError> {
    let environment_approval = approve_controlled_test_environment(input.environment)
        .map_err(ControlledIntegrationFlowError::EnvironmentRejected)?;

    if environment_approval.real_network_allowed
        || environment_approval.real_order_allowed
        || environment_approval.private_auth_allowed
        || environment_approval.live_trading_allowed
    {
        return Err(ControlledIntegrationFlowError::UnsafeRealSendAttempt);
    }

    if !input.binance_ws_event_received {
        return Err(ControlledIntegrationFlowError::WebSocketMockFailed);
    }

    if !input.vortex_core_broadcast_completed {
        return Err(ControlledIntegrationFlowError::CoreBroadcastMissing);
    }

    if !input.vortex_bot_event_received {
        return Err(ControlledIntegrationFlowError::BotEventMissing);
    }

    if !input.mocked_api_available {
        return Err(ControlledIntegrationFlowError::ApiMockUnavailable);
    }

    let entry_signal = evaluate_entry_rule(input.entry_rule, input.entry_policy)
        .map_err(ControlledIntegrationFlowError::NoEntrySignal)?;

    let risk_approval = evaluate_bot_risk_limits(input.risk_snapshot, input.risk_limits)
        .map_err(ControlledIntegrationFlowError::RiskRejected)?;

    let order = build_unsigned_maker_post_only_order(
        MakerPostOnlyOrderRequest {
            side: order_side_for_signal(entry_signal.direction),
            time_in_force: OrderTimeInForce::Gtc,
            price_scaled: safe_maker_price_for_signal(entry_signal.direction, input.market),
            size_scaled: input.order_size_scaled,
            expiration_unix_seconds: None,
        },
        input.market,
        input.account,
        input.current_unix_seconds,
    )
    .map_err(ControlledIntegrationFlowError::OrderBuildRejected)?;

    let dry_run = execute_order_dry_run(OrderDryRunInput {
        order,
        mode: DryRunOperationalMode::Simulation,
        flags: DryRunFeatureFlags {
            enable_live_trading: input.environment.feature_flags.enable_live_trading,
            enable_real_orders: input.environment.feature_flags.enable_real_orders,
        },
        risk: DryRunRiskSnapshot { approved: true },
        market: input.market,
        latency: DryRunLatencySnapshot {
            observed_latency_ms: risk_approval.observed_latency_ms,
            max_latency_ms: input.risk_limits.latency_limit_ms,
        },
        timeout: DryRunTimeoutSnapshot {
            planned_timeout_ms: input.planned_timeout_ms,
            max_timeout_ms: input.max_timeout_ms,
        },
        audit: DryRunAuditSnapshot {
            pre_execution_log_present: input.audit_pre_execution_log_present,
            correlation_id_present: input.audit_correlation_id_present,
        },
    })
    .map_err(ControlledIntegrationFlowError::DryRunRejected)?;

    if !dry_run.blocks_signature || !dry_run.blocks_send {
        return Err(ControlledIntegrationFlowError::UnsafeRealSendAttempt);
    }

    Ok(ControlledIntegrationFlowApproval {
        signal_direction: entry_signal.direction,
        dry_run,
        simulated_order_ready: true,
        real_send_attempted: false,
        private_auth_used: false,
    })
}

pub fn test_controlled_reconciliation_under_failures(
    input: ControlledReconciliationFailureInput,
) -> Result<ControlledReconciliationFailureDecision, ControlledReconciliationFailureError> {
    let environment_approval = approve_controlled_test_environment(input.environment)
        .map_err(ControlledReconciliationFailureError::EnvironmentRejected)?;

    if environment_approval.real_network_allowed
        || environment_approval.real_order_allowed
        || environment_approval.private_auth_allowed
        || environment_approval.live_trading_allowed
    {
        return Err(ControlledReconciliationFailureError::UnsafeRealActionAllowed);
    }

    let decision = match input.scenario {
        ControlledReconciliationFailureScenario::WebSocketDelayed => {
            decision_from_reconciliation(reconcile_state(reconciliation_input_with_ws_lag()))
        }
        ControlledReconciliationFailureScenario::ApiStateInconsistent => {
            decision_from_reconciliation(
                reconcile_state(reconciliation_input_with_api_divergence()),
            )
        }
        ControlledReconciliationFailureScenario::HangingOpenOrder => decision_from_post_send(
            validate_post_send_order_state(post_send_input_hanging_order()),
        ),
        ControlledReconciliationFailureScenario::PartialFill => decision_from_post_send(
            validate_post_send_order_state(post_send_input_partial_fill()),
        ),
        ControlledReconciliationFailureScenario::MatchingEngineRestart => {
            decision_from_matching_engine_restart(input.retry_policy, input.submission_retry_policy)
        }
        ControlledReconciliationFailureScenario::MissingApiSource => {
            decision_from_reconciliation(reconcile_state(reconciliation_input_missing_api()))
        }
    }?;

    if decision.assumes_ideal_state || decision.network_call_allowed || decision.real_order_allowed
    {
        return Err(ControlledReconciliationFailureError::UnsafeRealActionAllowed);
    }

    Ok(decision)
}

pub fn validate_pre_flight_checklist(
    checklist: PreFlightChecklist,
) -> Result<PreFlightApproval, PreFlightError> {
    if !checklist.ntp_synchronized {
        return Err(PreFlightError::MissingItem {
            item: PreFlightItem::Ntp,
        });
    }

    if checklist.mode == OperationalMode::LiveTrading {
        return Err(PreFlightError::LiveTradingBlocked);
    }

    if checklist.feature_flags.enable_live_trading || checklist.feature_flags.enable_real_orders {
        return Err(PreFlightError::InvalidItem {
            item: PreFlightItem::FeatureFlags,
        });
    }

    if !checklist.configuration_loaded {
        return Err(PreFlightError::MissingItem {
            item: PreFlightItem::Configuration,
        });
    }

    if !checklist.secrets_available {
        return Err(PreFlightError::MissingItem {
            item: PreFlightItem::Secrets,
        });
    }

    if checklist.private_key_present || checklist.clob_l2_credentials_present {
        return Err(PreFlightError::UnsafeSecretMaterialPresent);
    }

    if !checklist.risk_limits_loaded {
        return Err(PreFlightError::MissingItem {
            item: PreFlightItem::RiskLimits,
        });
    }

    if !checklist.market_open {
        return Err(PreFlightError::InvalidItem {
            item: PreFlightItem::MarketOpen,
        });
    }

    if !checklist.tick_size_valid {
        return Err(PreFlightError::InvalidItem {
            item: PreFlightItem::TickSize,
        });
    }

    if !checklist.fee_validated {
        return Err(PreFlightError::MissingItem {
            item: PreFlightItem::Fees,
        });
    }

    if !checklist.balance_snapshot_available {
        return Err(PreFlightError::MissingItem {
            item: PreFlightItem::Balance,
        });
    }

    if !checklist.websocket_ready {
        return Err(PreFlightError::MissingItem {
            item: PreFlightItem::WebSocket,
        });
    }

    if !checklist.api_ready {
        return Err(PreFlightError::MissingItem {
            item: PreFlightItem::Api,
        });
    }

    if !checklist.logs_ready {
        return Err(PreFlightError::MissingItem {
            item: PreFlightItem::Logs,
        });
    }

    if !checklist.read_only_approved {
        return Err(PreFlightError::MissingItem {
            item: PreFlightItem::ReadOnly,
        });
    }

    if !checklist.dry_run_approved {
        return Err(PreFlightError::MissingItem {
            item: PreFlightItem::DryRun,
        });
    }

    if !checklist.kill_switch_ready {
        return Err(PreFlightError::MissingItem {
            item: PreFlightItem::KillSwitch,
        });
    }

    Ok(PreFlightApproval {
        target_state: BotState::Ready,
        pilot_start_allowed: true,
        live_trading_allowed: false,
        real_order_allowed: false,
        private_auth_allowed: false,
    })
}

pub fn execute_simulation_pilot(
    input: SimulationPilotInput,
) -> Result<SimulationPilotReport, SimulationPilotError> {
    let pre_flight = validate_pre_flight_checklist(input.pre_flight)
        .map_err(SimulationPilotError::PreFlightRejected)?;

    if input.pre_flight.mode != OperationalMode::Simulation {
        return Err(SimulationPilotError::InvalidMode);
    }

    if pre_flight.live_trading_allowed
        || pre_flight.real_order_allowed
        || pre_flight.private_auth_allowed
    {
        return Err(SimulationPilotError::UnsafeRealSurfaceDetected);
    }

    if !input.logs_captured {
        return Err(SimulationPilotError::LogsMissing);
    }

    if !input.metrics_captured {
        return Err(SimulationPilotError::MetricsMissing);
    }

    if input.signals_evaluated == 0 {
        return Err(SimulationPilotError::NoSignalsEvaluated);
    }

    if input.risk_checks_completed == 0 {
        return Err(SimulationPilotError::RiskChecksMissing);
    }

    if input.simulated_executions_completed == 0 {
        return Err(SimulationPilotError::SimulatedExecutionMissing);
    }

    if input.observed_divergences > 0 {
        return Err(SimulationPilotError::DivergenceDetected);
    }

    let flow = test_controlled_integration_flow_without_real_send(input.flow)
        .map_err(SimulationPilotError::FlowRejected)?;
    let order_cycle = measure_simulated_order_cycle(input.order_cycle)
        .map_err(SimulationPilotError::OrderCycleRejected)?;

    if flow.real_send_attempted
        || flow.private_auth_used
        || !flow.dry_run.blocks_signature
        || !flow.dry_run.blocks_send
        || order_cycle.network_call_allowed
        || order_cycle.real_order_allowed
        || order_cycle.private_auth_allowed
        || order_cycle.action != SimulatedOrderCycleAction::ApproveCycle
    {
        return Err(SimulationPilotError::UnsafeRealSurfaceDetected);
    }

    Ok(SimulationPilotReport {
        target_state: BotState::Monitoring,
        signals_evaluated: input.signals_evaluated,
        risk_checks_completed: input.risk_checks_completed,
        simulated_executions_completed: input.simulated_executions_completed,
        total_cycle_ms: order_cycle.total_cycle_ms,
        logs_captured: input.logs_captured,
        metrics_captured: input.metrics_captured,
        real_order_attempted: false,
        private_auth_used: false,
        promotion_to_paper_trading_allowed: false,
    })
}

pub fn execute_paper_trading_pilot(
    input: PaperTradingPilotInput,
) -> Result<PaperTradingPilotReport, PaperTradingPilotError> {
    let pre_flight = validate_pre_flight_checklist(input.pre_flight)
        .map_err(PaperTradingPilotError::PreFlightRejected)?;

    if input.pre_flight.mode != OperationalMode::PaperTrading {
        return Err(PaperTradingPilotError::InvalidMode);
    }

    if pre_flight.live_trading_allowed
        || pre_flight.real_order_allowed
        || pre_flight.private_auth_allowed
    {
        return Err(PaperTradingPilotError::UnsafeRealSurfaceDetected);
    }

    if !input.public_read_only_data_observed {
        return Err(PaperTradingPilotError::PublicReadOnlyMissing);
    }

    if input.private_read_only_used {
        return Err(PaperTradingPilotError::PrivateReadOnlyBlocked);
    }

    if input.authenticated_user_channel_used {
        return Err(PaperTradingPilotError::AuthenticatedUserChannelBlocked);
    }

    if !input.dry_run_completed {
        return Err(PaperTradingPilotError::DryRunMissing);
    }

    if !input.dry_run_audit_written {
        return Err(PaperTradingPilotError::DryRunAuditMissing);
    }

    if input.risk_checks_completed == 0 {
        return Err(PaperTradingPilotError::RiskChecksMissing);
    }

    if input.signals_from_read_only_data == 0 {
        return Err(PaperTradingPilotError::NoReadOnlySignals);
    }

    if !input.latency_within_policy {
        return Err(PaperTradingPilotError::LatencyRejected);
    }

    if !input.reconciliation_completed {
        return Err(PaperTradingPilotError::ReconciliationMissing);
    }

    if input.real_order_attempted {
        return Err(PaperTradingPilotError::RealOrderAttempted);
    }

    if input.real_cancel_attempted {
        return Err(PaperTradingPilotError::RealCancelAttempted);
    }

    if input.observed_divergences > 0 {
        return Err(PaperTradingPilotError::DivergenceDetected);
    }

    let order_cycle = measure_simulated_order_cycle(input.order_cycle)
        .map_err(PaperTradingPilotError::OrderCycleRejected)?;

    if order_cycle.network_call_allowed
        || order_cycle.real_order_allowed
        || order_cycle.private_auth_allowed
        || order_cycle.action != SimulatedOrderCycleAction::ApproveCycle
    {
        return Err(PaperTradingPilotError::UnsafeRealSurfaceDetected);
    }

    Ok(PaperTradingPilotReport {
        target_state: BotState::Monitoring,
        public_read_only_data_observed: true,
        dry_run_completed: true,
        risk_checks_completed: input.risk_checks_completed,
        signals_from_read_only_data: input.signals_from_read_only_data,
        total_cycle_ms: order_cycle.total_cycle_ms,
        reconciliation_completed: true,
        real_order_attempted: false,
        real_cancel_attempted: false,
        private_auth_used: false,
        live_trading_evaluation_allowed: false,
    })
}

pub fn measure_simulated_order_cycle(
    input: SimulatedOrderCycleInput,
) -> Result<SimulatedOrderCycleReport, SimulatedOrderCycleError> {
    let environment_approval = approve_controlled_test_environment(input.environment)
        .map_err(SimulatedOrderCycleError::EnvironmentRejected)?;

    if environment_approval.real_network_allowed
        || environment_approval.real_order_allowed
        || environment_approval.private_auth_allowed
        || environment_approval.live_trading_allowed
    {
        return Err(SimulatedOrderCycleError::UnsafeRealActionAllowed);
    }

    input.policy.validate()?;
    validate_simulated_order_cycle_observation(input.policy, input.observation)?;

    let total_cycle_ms = input
        .observation
        .order_build_ms
        .checked_add(input.observation.dry_run_ms)
        .and_then(|total| total.checked_add(input.observation.response_wait_ms))
        .and_then(|total| total.checked_add(input.observation.cancel_simulation_ms))
        .and_then(|total| total.checked_add(input.observation.reconciliation_ms))
        .ok_or(SimulatedOrderCycleError::Overflow)?;

    if total_cycle_ms > input.policy.max_total_cycle_ms {
        return Err(SimulatedOrderCycleError::CycleDelayedAbortOrder);
    }

    let action = match input.observation.scenario {
        SimulatedOrderCycleScenario::FastResponse => SimulatedOrderCycleAction::ApproveCycle,
        SimulatedOrderCycleScenario::SlowResponse | SimulatedOrderCycleScenario::NoResponse => {
            SimulatedOrderCycleAction::AbortOrder
        }
        SimulatedOrderCycleScenario::AmbiguousResponse => {
            SimulatedOrderCycleAction::RevalidateBeforeNextAction
        }
    };

    Ok(SimulatedOrderCycleReport {
        action,
        target_state: match action {
            SimulatedOrderCycleAction::ApproveCycle => BotState::Monitoring,
            SimulatedOrderCycleAction::AbortOrder
            | SimulatedOrderCycleAction::RevalidateBeforeNextAction => BotState::Locked,
        },
        total_cycle_ms,
        network_call_allowed: false,
        real_order_allowed: false,
        private_auth_allowed: false,
        assumes_execution_success: false,
    })
}

fn validate_simulated_order_cycle_observation(
    policy: SimulatedOrderCyclePolicy,
    observation: SimulatedOrderCycleObservation,
) -> Result<(), SimulatedOrderCycleError> {
    if !observation.order_built {
        return Err(SimulatedOrderCycleError::OrderBuildMissing);
    }

    if !observation.dry_run_approved {
        return Err(SimulatedOrderCycleError::DryRunMissing);
    }

    if !observation.timeout_evaluated {
        return Err(SimulatedOrderCycleError::TimeoutNotEvaluated);
    }

    if !observation.reconciliation_completed {
        return Err(SimulatedOrderCycleError::ReconciliationMissing);
    }

    if observation.order_build_ms > policy.max_order_build_ms {
        return Err(SimulatedOrderCycleError::OrderBuildTooSlow);
    }

    if observation.dry_run_ms > policy.max_dry_run_ms {
        return Err(SimulatedOrderCycleError::DryRunTooSlow);
    }

    if observation.cancel_simulation_ms > policy.max_cancel_simulation_ms {
        return Err(SimulatedOrderCycleError::CancelSimulationTooSlow);
    }

    if observation.reconciliation_ms > policy.max_reconciliation_ms {
        return Err(SimulatedOrderCycleError::ReconciliationTooSlow);
    }

    if matches!(
        observation.scenario,
        SimulatedOrderCycleScenario::SlowResponse | SimulatedOrderCycleScenario::NoResponse
    ) && !observation.simulated_cancel_completed
    {
        return Err(SimulatedOrderCycleError::SimulatedCancelMissing);
    }

    if observation.scenario == SimulatedOrderCycleScenario::NoResponse
        && observation.response_wait_ms < policy.order_timeout_ms
    {
        return Err(SimulatedOrderCycleError::TimeoutNotEvaluated);
    }

    if observation.scenario == SimulatedOrderCycleScenario::AmbiguousResponse
        && !observation.response_was_ambiguous
    {
        return Err(SimulatedOrderCycleError::InconsistentAmbiguousResponse);
    }

    if observation.scenario != SimulatedOrderCycleScenario::AmbiguousResponse
        && observation.response_was_ambiguous
    {
        return Err(SimulatedOrderCycleError::InconsistentAmbiguousResponse);
    }

    Ok(())
}

fn decision_from_reconciliation(
    result: Result<ReconciliationDecision, ReconciliationError>,
) -> Result<ControlledReconciliationFailureDecision, ControlledReconciliationFailureError> {
    match result {
        Ok(ReconciliationDecision::Continue {
            authoritative_state,
        }) => Ok(safe_reconciliation_decision(
            ControlledReconciliationFailureAction::Continue,
            authoritative_state,
        )),
        Ok(ReconciliationDecision::Revalidate {
            authoritative_state,
            reason: ReconciliationReason::WebSocketLagged,
        }) => Ok(safe_reconciliation_decision(
            ControlledReconciliationFailureAction::Revalidate,
            authoritative_state,
        )),
        Err(error) => match error.failure_action() {
            ReconciliationFailureAction::MoveToLocked => Ok(safe_reconciliation_decision(
                ControlledReconciliationFailureAction::Lock,
                BotState::Locked,
            )),
            ReconciliationFailureAction::MoveToError => Ok(safe_reconciliation_decision(
                ControlledReconciliationFailureAction::Error,
                BotState::Error,
            )),
        },
    }
}

fn decision_from_post_send(
    result: Result<PostSendValidationResult, PostSendValidationError>,
) -> Result<ControlledReconciliationFailureDecision, ControlledReconciliationFailureError> {
    let result = result.map_err(ControlledReconciliationFailureError::PostSendValidationFailed)?;

    if result.assumes_execution_success {
        return Err(ControlledReconciliationFailureError::UnsafeRealActionAllowed);
    }

    let action = match result.action {
        PostSendValidationAction::PartialFillCancelRemainderAndReconcile => {
            ControlledReconciliationFailureAction::ReconcilePartialFill
        }
        PostSendValidationAction::HangingOrderRequiresCancelPlan => {
            ControlledReconciliationFailureAction::CancelPlanRequired
        }
        PostSendValidationAction::DelayedResponseRevalidateLater => {
            ControlledReconciliationFailureAction::Revalidate
        }
        PostSendValidationAction::DivergenceRequiresLock => {
            ControlledReconciliationFailureAction::Lock
        }
        PostSendValidationAction::NoFillKeepMonitoring
        | PostSendValidationAction::FullFillReconcilePosition => {
            ControlledReconciliationFailureAction::Continue
        }
    };

    Ok(safe_reconciliation_decision(action, BotState::Monitoring))
}

fn decision_from_matching_engine_restart(
    retry_policy: RetryPolicy,
    submission_retry_policy: OrderSubmissionRetryPolicy,
) -> Result<ControlledReconciliationFailureDecision, ControlledReconciliationFailureError> {
    let rate_limit_decision = RateLimitDecision {
        action: RateLimitAction::BackoffRequiredByRateLimit,
        retry_allowed: false,
        backoff_required: true,
        exceeded_internal_limit: false,
        exceeded_concurrency_limit: false,
    };
    let retry = evaluate_retry_strategy(
        retry_policy,
        RetryObservation {
            failure: RetryFailureKind::MatchingEngineRestart425,
            attempts_already_used: 0,
            rate_limit_decision: Some(rate_limit_decision),
        },
    )
    .map_err(ControlledReconciliationFailureError::RetryRejected)?;

    if retry.action != RetryAction::RetryAfterBackoff || !retry.retry_allowed {
        return Err(ControlledReconciliationFailureError::UnsafeRealActionAllowed);
    }

    let submission = classify_order_submission_observation(
        OrderSubmissionObservation::Server5xx,
        submission_retry_policy,
    )
    .map_err(ControlledReconciliationFailureError::SubmissionClassificationFailed)?;

    if submission.assumes_execution_success {
        return Err(ControlledReconciliationFailureError::UnsafeRealActionAllowed);
    }

    Ok(safe_reconciliation_decision(
        ControlledReconciliationFailureAction::RetryWithBackoff,
        retry.target_state_on_failure,
    ))
}

const fn order_side_for_signal(direction: EntrySignalDirection) -> OrderSide {
    match direction {
        EntrySignalDirection::Long => OrderSide::Buy,
        EntrySignalDirection::Short => OrderSide::Sell,
    }
}

const fn safe_maker_price_for_signal(
    direction: EntrySignalDirection,
    market: MarketExecutionContext,
) -> u64 {
    match direction {
        EntrySignalDirection::Long => match market.best_bid_price_scaled {
            Some(price) => price,
            None => market.tick_size_scaled,
        },
        EntrySignalDirection::Short => match market.best_ask_price_scaled {
            Some(price) => price,
            None => market.tick_size_scaled,
        },
    }
}

const fn safe_reconciliation_decision(
    action: ControlledReconciliationFailureAction,
    target_state: BotState,
) -> ControlledReconciliationFailureDecision {
    ControlledReconciliationFailureDecision {
        action,
        target_state,
        assumes_ideal_state: false,
        network_call_allowed: false,
        real_order_allowed: false,
    }
}

fn reconciliation_input_with_ws_lag() -> ReconciliationInput {
    ReconciliationInput {
        local_state: source_state(ReconciliationSource::LocalState, BotState::Monitoring, 10),
        api_state: source_state(ReconciliationSource::ApiState, BotState::Monitoring, 10),
        websocket_state: source_state(ReconciliationSource::WebSocketState, BotState::Ready, 10),
        open_orders: OpenOrdersSnapshot {
            open_orders_count: Some(0),
            age_ms: 10,
        },
        position: PositionSnapshot {
            confirmed_position_units: Some(0),
            age_ms: 10,
        },
        balance: BalanceSnapshot {
            available_balance_units: Some(1_000),
            age_ms: 10,
        },
        max_source_age_ms: 50,
    }
}

fn reconciliation_input_with_api_divergence() -> ReconciliationInput {
    ReconciliationInput {
        api_state: source_state(ReconciliationSource::ApiState, BotState::Entering, 10),
        ..reconciliation_input_with_ws_lag()
    }
}

fn reconciliation_input_missing_api() -> ReconciliationInput {
    ReconciliationInput {
        api_state: SourceStateSnapshot {
            source: ReconciliationSource::ApiState,
            state: None,
            age_ms: 10,
        },
        ..reconciliation_input_with_ws_lag()
    }
}

const fn source_state(
    source: ReconciliationSource,
    state: BotState,
    age_ms: u64,
) -> SourceStateSnapshot {
    SourceStateSnapshot {
        source,
        state: Some(state),
        age_ms,
    }
}

fn post_send_input_hanging_order() -> PostSendValidationInput {
    PostSendValidationInput {
        order: PostSendOrderSnapshot {
            age_ms: 301,
            size_matched_scaled: 0,
            ..post_send_input_partial_fill().order
        },
        trades: PostSendTradesSnapshot {
            confirmed_fill_size_scaled: 0,
            ..post_send_input_partial_fill().trades
        },
        position: PostSendPositionSnapshot {
            position_delta_scaled: 0,
            ..post_send_input_partial_fill().position
        },
        ..post_send_input_partial_fill()
    }
}

fn post_send_input_partial_fill() -> PostSendValidationInput {
    PostSendValidationInput {
        submitted_order_size_scaled: 1_000,
        submission_decision: OrderSubmissionDecision {
            action: execution_engine::OrderSubmissionRecoveryAction::RevalidateOrderState,
            retry_allowed: false,
            assumes_execution_success: false,
            requires_open_orders_check: true,
            requires_fills_check: true,
        },
        response_delayed: false,
        order: PostSendOrderSnapshot {
            checked: true,
            found: true,
            status: PostSendOrderStatus::Live,
            original_size_scaled: 1_000,
            size_matched_scaled: 400,
            present_in_open_orders: true,
            age_ms: 100,
        },
        trades: PostSendTradesSnapshot {
            checked: true,
            confirmed_fill_size_scaled: 400,
            pending_fill_size_scaled: 0,
            failed_fill_size_scaled: 0,
        },
        position: PostSendPositionSnapshot {
            checked: true,
            position_delta_scaled: 400,
        },
        policy: PostSendValidationPolicy {
            max_pending_age_ms: 300,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::{
        execute_paper_trading_pilot, execute_simulation_pilot, measure_simulated_order_cycle,
        test_controlled_integration_flow_without_real_send,
        test_controlled_reconciliation_under_failures, validate_pre_flight_checklist,
        ControlledIntegrationFlowApproval, ControlledIntegrationFlowError,
        ControlledIntegrationFlowInput, ControlledReconciliationFailureAction,
        ControlledReconciliationFailureInput, ControlledReconciliationFailureScenario,
        PaperTradingPilotError, PaperTradingPilotInput, PreFlightChecklist, PreFlightError,
        PreFlightItem, SimulatedOrderCycleAction, SimulatedOrderCycleError,
        SimulatedOrderCycleInput, SimulatedOrderCycleObservation, SimulatedOrderCyclePolicy,
        SimulatedOrderCycleScenario, SimulationPilotError, SimulationPilotInput,
    };
    use decision_engine::{
        DecisionFeatureFlags, DecisionOperationalMode, DecisionOperationalState, EntryRuleError,
        EntryRuleInput, EntryRulePolicy, EntrySignalDirection,
    };
    use execution_engine::{
        AccountExecutionSnapshot, MarketExecutionContext, OrderDryRunError, OrderSide,
        OrderSubmissionRetryPolicy,
    };
    use risk_engine::{BotRiskLimits, RiskLimitError, RiskOperationalState, RiskSnapshot};
    use vortex_shared::bot_state::BotState;
    use vortex_shared::controlled_test_environment::ControlledTestEnvironment;
    use vortex_shared::feature_flags::FeatureFlags;
    use vortex_shared::operational_mode::OperationalMode;
    use vortex_shared::rate_limit_policy::RetryPolicy;

    fn flow_input() -> ControlledIntegrationFlowInput {
        ControlledIntegrationFlowInput {
            environment: ControlledTestEnvironment::SAFE_LOCAL_MOCKS,
            binance_ws_event_received: true,
            vortex_core_broadcast_completed: true,
            vortex_bot_event_received: true,
            mocked_api_available: true,
            entry_rule: EntryRuleInput {
                order_flow_imbalance_scaled: 10_000,
                cumulative_volume_delta_scaled: 8_000,
                cross_market_delta_abs_scaled: 5_000,
                volatility_std_dev_scaled: 2_000,
                observed_latency_ms: 25,
                state: DecisionOperationalState::Ready,
                mode: DecisionOperationalMode::Simulation,
                flags: DecisionFeatureFlags {
                    enable_live_trading: false,
                    enable_real_orders: false,
                },
            },
            entry_policy: EntryRulePolicy::DEFAULT_SAFE,
            risk_snapshot: RiskSnapshot {
                current_position_size_scaled: 0,
                proposed_order_size_scaled: 1_000,
                realized_daily_loss_scaled: 0,
                projected_order_loss_scaled: 0,
                trades_executed_today: 0,
                observed_latency_ms: 25,
                state: RiskOperationalState::Ready,
            },
            risk_limits: BotRiskLimits {
                max_position_size_scaled: 2_000,
                max_daily_loss_scaled: 1_000,
                max_trades_per_day: 5,
                latency_limit_ms: 50,
            },
            market: MarketExecutionContext {
                market_open: true,
                accepting_orders: true,
                token_id_present: true,
                tick_size_scaled: 100,
                min_order_size_scaled: 100,
                best_bid_price_scaled: Some(4_900),
                best_ask_price_scaled: Some(5_100),
                maker_fee_rate_bps: Some(0),
                taker_fee_rate_bps: Some(8),
                fees_enabled: true,
                neg_risk: false,
            },
            account: AccountExecutionSnapshot {
                available_collateral_scaled: 10_000,
                available_shares_scaled: 10_000,
            },
            order_size_scaled: 1_000,
            current_unix_seconds: 1_777_000_000,
            planned_timeout_ms: 300,
            max_timeout_ms: 500,
            audit_pre_execution_log_present: true,
            audit_correlation_id_present: true,
        }
    }

    fn assert_safe_block(error: ControlledIntegrationFlowError) {
        assert!(error.returns_safe_state());
    }

    fn reconciliation_input(
        scenario: ControlledReconciliationFailureScenario,
    ) -> ControlledReconciliationFailureInput {
        ControlledReconciliationFailureInput {
            environment: ControlledTestEnvironment::SAFE_LOCAL_MOCKS,
            scenario,
            retry_policy: RetryPolicy::DEFAULT_SAFE,
            submission_retry_policy: OrderSubmissionRetryPolicy {
                max_retry_attempts: 2,
                backoff_required: true,
            },
        }
    }

    fn simulated_cycle_observation(
        scenario: SimulatedOrderCycleScenario,
    ) -> SimulatedOrderCycleObservation {
        SimulatedOrderCycleObservation {
            scenario,
            order_build_ms: 5,
            dry_run_ms: 10,
            response_wait_ms: 20,
            cancel_simulation_ms: 0,
            reconciliation_ms: 15,
            order_built: true,
            dry_run_approved: true,
            timeout_evaluated: true,
            simulated_cancel_completed: false,
            reconciliation_completed: true,
            response_was_ambiguous: false,
        }
    }

    fn simulated_cycle_input(scenario: SimulatedOrderCycleScenario) -> SimulatedOrderCycleInput {
        SimulatedOrderCycleInput {
            environment: ControlledTestEnvironment::SAFE_LOCAL_MOCKS,
            policy: SimulatedOrderCyclePolicy::DEFAULT_SAFE,
            observation: simulated_cycle_observation(scenario),
        }
    }

    fn pre_flight_checklist() -> PreFlightChecklist {
        PreFlightChecklist {
            ntp_synchronized: true,
            mode: OperationalMode::Simulation,
            feature_flags: FeatureFlags::DEFAULT_SAFE,
            configuration_loaded: true,
            secrets_available: true,
            private_key_present: false,
            clob_l2_credentials_present: false,
            risk_limits_loaded: true,
            market_open: true,
            tick_size_valid: true,
            fee_validated: true,
            balance_snapshot_available: true,
            websocket_ready: true,
            api_ready: true,
            logs_ready: true,
            read_only_approved: true,
            dry_run_approved: true,
            kill_switch_ready: true,
        }
    }

    fn simulation_pilot_input() -> SimulationPilotInput {
        SimulationPilotInput {
            pre_flight: pre_flight_checklist(),
            flow: flow_input(),
            order_cycle: simulated_cycle_input(SimulatedOrderCycleScenario::FastResponse),
            logs_captured: true,
            metrics_captured: true,
            signals_evaluated: 12,
            risk_checks_completed: 12,
            simulated_executions_completed: 1,
            observed_divergences: 0,
        }
    }

    fn paper_trading_pilot_input() -> PaperTradingPilotInput {
        PaperTradingPilotInput {
            pre_flight: PreFlightChecklist {
                mode: OperationalMode::PaperTrading,
                ..pre_flight_checklist()
            },
            order_cycle: simulated_cycle_input(SimulatedOrderCycleScenario::FastResponse),
            public_read_only_data_observed: true,
            private_read_only_used: false,
            authenticated_user_channel_used: false,
            dry_run_completed: true,
            dry_run_audit_written: true,
            risk_checks_completed: 12,
            signals_from_read_only_data: 12,
            latency_within_policy: true,
            reconciliation_completed: true,
            real_order_attempted: false,
            real_cancel_attempted: false,
            observed_divergences: 0,
        }
    }

    #[test]
    fn approves_complete_mocked_flow_without_real_send() {
        let approval = test_controlled_integration_flow_without_real_send(flow_input()).unwrap();

        assert_eq!(approval.signal_direction, EntrySignalDirection::Long);
        assert_eq!(approval.dry_run.order.side, OrderSide::Buy);
        assert!(approval.dry_run.blocks_signature);
        assert!(approval.dry_run.blocks_send);
        assert!(approval.simulated_order_ready);
        assert!(!approval.real_send_attempted);
        assert!(!approval.private_auth_used);
    }

    #[test]
    fn blocks_flow_when_no_signal_is_generated() {
        let error =
            test_controlled_integration_flow_without_real_send(ControlledIntegrationFlowInput {
                entry_rule: EntryRuleInput {
                    order_flow_imbalance_scaled: 0,
                    ..flow_input().entry_rule
                },
                ..flow_input()
            })
            .unwrap_err();

        assert_eq!(
            error,
            ControlledIntegrationFlowError::NoEntrySignal(
                EntryRuleError::OrderFlowImbalanceBelowThreshold
            )
        );
        assert_safe_block(error);
    }

    #[test]
    fn blocks_flow_when_risk_rejects() {
        let error =
            test_controlled_integration_flow_without_real_send(ControlledIntegrationFlowInput {
                risk_snapshot: RiskSnapshot {
                    proposed_order_size_scaled: 3_000,
                    ..flow_input().risk_snapshot
                },
                ..flow_input()
            })
            .unwrap_err();

        assert_eq!(
            error,
            ControlledIntegrationFlowError::RiskRejected(RiskLimitError::PositionLimitExceeded)
        );
        assert_safe_block(error);
    }

    #[test]
    fn blocks_flow_when_latency_is_high() {
        let error =
            test_controlled_integration_flow_without_real_send(ControlledIntegrationFlowInput {
                entry_rule: EntryRuleInput {
                    observed_latency_ms: 51,
                    ..flow_input().entry_rule
                },
                ..flow_input()
            })
            .unwrap_err();

        assert_eq!(
            error,
            ControlledIntegrationFlowError::NoEntrySignal(EntryRuleError::LatencyExceeded)
        );
        assert_safe_block(error);
    }

    #[test]
    fn blocks_flow_when_websocket_mock_fails() {
        let error =
            test_controlled_integration_flow_without_real_send(ControlledIntegrationFlowInput {
                binance_ws_event_received: false,
                ..flow_input()
            })
            .unwrap_err();

        assert_eq!(error, ControlledIntegrationFlowError::WebSocketMockFailed);
        assert_safe_block(error);
    }

    #[test]
    fn blocks_flow_when_api_mock_is_unavailable() {
        let error =
            test_controlled_integration_flow_without_real_send(ControlledIntegrationFlowInput {
                mocked_api_available: false,
                ..flow_input()
            })
            .unwrap_err();

        assert_eq!(error, ControlledIntegrationFlowError::ApiMockUnavailable);
        assert_safe_block(error);
    }

    #[test]
    fn blocks_flow_when_live_flag_is_enabled() {
        let error =
            test_controlled_integration_flow_without_real_send(ControlledIntegrationFlowInput {
                environment: ControlledTestEnvironment {
                    feature_flags: FeatureFlags {
                        enable_live_trading: true,
                        ..FeatureFlags::DEFAULT_SAFE
                    },
                    ..ControlledTestEnvironment::SAFE_LOCAL_MOCKS
                },
                entry_rule: EntryRuleInput {
                    flags: DecisionFeatureFlags {
                        enable_live_trading: true,
                        enable_real_orders: false,
                    },
                    ..flow_input().entry_rule
                },
                ..flow_input()
            })
            .unwrap_err();

        assert!(matches!(
            error,
            ControlledIntegrationFlowError::EnvironmentRejected(_)
        ));
        assert_safe_block(error);
    }

    #[test]
    fn blocks_flow_when_dry_run_audit_is_missing() {
        let error =
            test_controlled_integration_flow_without_real_send(ControlledIntegrationFlowInput {
                audit_pre_execution_log_present: false,
                ..flow_input()
            })
            .unwrap_err();

        assert_eq!(
            error,
            ControlledIntegrationFlowError::DryRunRejected(OrderDryRunError::AuditRejected)
        );
        assert_safe_block(error);
    }

    #[test]
    fn approves_short_signal_as_simulated_sell_without_real_send() {
        let approval: ControlledIntegrationFlowApproval =
            test_controlled_integration_flow_without_real_send(ControlledIntegrationFlowInput {
                entry_rule: EntryRuleInput {
                    order_flow_imbalance_scaled: -10_000,
                    cumulative_volume_delta_scaled: -8_000,
                    state: DecisionOperationalState::Monitoring,
                    ..flow_input().entry_rule
                },
                risk_snapshot: RiskSnapshot {
                    state: RiskOperationalState::Monitoring,
                    ..flow_input().risk_snapshot
                },
                ..flow_input()
            })
            .unwrap();

        assert_eq!(approval.signal_direction, EntrySignalDirection::Short);
        assert_eq!(approval.dry_run.order.side, OrderSide::Sell);
        assert!(approval.dry_run.blocks_send);
        assert!(!approval.real_send_attempted);
    }

    #[test]
    fn revalidates_when_websocket_is_delayed() {
        let decision = test_controlled_reconciliation_under_failures(reconciliation_input(
            ControlledReconciliationFailureScenario::WebSocketDelayed,
        ))
        .unwrap();

        assert_eq!(
            decision.action,
            ControlledReconciliationFailureAction::Revalidate
        );
        assert_eq!(decision.target_state, BotState::Monitoring);
        assert!(!decision.assumes_ideal_state);
        assert!(!decision.network_call_allowed);
    }

    #[test]
    fn locks_when_api_state_is_inconsistent() {
        let decision = test_controlled_reconciliation_under_failures(reconciliation_input(
            ControlledReconciliationFailureScenario::ApiStateInconsistent,
        ))
        .unwrap();

        assert_eq!(decision.action, ControlledReconciliationFailureAction::Lock);
        assert_eq!(decision.target_state, BotState::Locked);
        assert!(!decision.real_order_allowed);
    }

    #[test]
    fn requires_cancel_plan_for_hanging_open_order_without_real_cancel() {
        let decision = test_controlled_reconciliation_under_failures(reconciliation_input(
            ControlledReconciliationFailureScenario::HangingOpenOrder,
        ))
        .unwrap();

        assert_eq!(
            decision.action,
            ControlledReconciliationFailureAction::CancelPlanRequired
        );
        assert_eq!(decision.target_state, BotState::Monitoring);
        assert!(!decision.network_call_allowed);
        assert!(!decision.real_order_allowed);
    }

    #[test]
    fn reconciles_partial_fill_without_assuming_completion() {
        let decision = test_controlled_reconciliation_under_failures(reconciliation_input(
            ControlledReconciliationFailureScenario::PartialFill,
        ))
        .unwrap();

        assert_eq!(
            decision.action,
            ControlledReconciliationFailureAction::ReconcilePartialFill
        );
        assert!(!decision.assumes_ideal_state);
    }

    #[test]
    fn recovers_matching_engine_restart_with_limited_backoff() {
        let decision = test_controlled_reconciliation_under_failures(reconciliation_input(
            ControlledReconciliationFailureScenario::MatchingEngineRestart,
        ))
        .unwrap();

        assert_eq!(
            decision.action,
            ControlledReconciliationFailureAction::RetryWithBackoff
        );
        assert_eq!(decision.target_state, BotState::Error);
        assert!(!decision.assumes_ideal_state);
    }

    #[test]
    fn moves_to_error_when_api_source_is_missing() {
        let decision = test_controlled_reconciliation_under_failures(reconciliation_input(
            ControlledReconciliationFailureScenario::MissingApiSource,
        ))
        .unwrap();

        assert_eq!(
            decision.action,
            ControlledReconciliationFailureAction::Error
        );
        assert_eq!(decision.target_state, BotState::Error);
    }

    #[test]
    fn approves_fast_simulated_order_cycle_within_policy() {
        let report = measure_simulated_order_cycle(simulated_cycle_input(
            SimulatedOrderCycleScenario::FastResponse,
        ))
        .unwrap();

        assert_eq!(report.action, SimulatedOrderCycleAction::ApproveCycle);
        assert_eq!(report.target_state, BotState::Monitoring);
        assert_eq!(report.total_cycle_ms, 50);
        assert!(!report.network_call_allowed);
        assert!(!report.real_order_allowed);
        assert!(!report.private_auth_allowed);
        assert!(!report.assumes_execution_success);
    }

    #[test]
    fn aborts_slow_simulated_order_cycle() {
        let input = SimulatedOrderCycleInput {
            observation: SimulatedOrderCycleObservation {
                scenario: SimulatedOrderCycleScenario::SlowResponse,
                response_wait_ms: 230,
                simulated_cancel_completed: true,
                cancel_simulation_ms: 20,
                reconciliation_ms: 40,
                ..simulated_cycle_observation(SimulatedOrderCycleScenario::SlowResponse)
            },
            ..simulated_cycle_input(SimulatedOrderCycleScenario::SlowResponse)
        };

        let error = measure_simulated_order_cycle(input).unwrap_err();

        assert_eq!(error, SimulatedOrderCycleError::CycleDelayedAbortOrder);
        assert!(error.returns_safe_state());
    }

    #[test]
    fn aborts_no_response_cycle_after_timeout_with_simulated_cancel() {
        let input = SimulatedOrderCycleInput {
            policy: SimulatedOrderCyclePolicy {
                max_total_cycle_ms: 500,
                ..SimulatedOrderCyclePolicy::DEFAULT_SAFE
            },
            observation: SimulatedOrderCycleObservation {
                scenario: SimulatedOrderCycleScenario::NoResponse,
                response_wait_ms: SimulatedOrderCyclePolicy::DEFAULT_SAFE.order_timeout_ms,
                simulated_cancel_completed: true,
                cancel_simulation_ms: 20,
                reconciliation_ms: 40,
                ..simulated_cycle_observation(SimulatedOrderCycleScenario::NoResponse)
            },
            ..simulated_cycle_input(SimulatedOrderCycleScenario::NoResponse)
        };

        let report = measure_simulated_order_cycle(input).unwrap();

        assert_eq!(report.action, SimulatedOrderCycleAction::AbortOrder);
        assert_eq!(report.target_state, BotState::Locked);
        assert_eq!(report.total_cycle_ms, 375);
        assert!(!report.assumes_execution_success);
    }

    #[test]
    fn revalidates_ambiguous_simulated_order_cycle_before_next_action() {
        let input = SimulatedOrderCycleInput {
            observation: SimulatedOrderCycleObservation {
                scenario: SimulatedOrderCycleScenario::AmbiguousResponse,
                response_was_ambiguous: true,
                reconciliation_ms: 40,
                ..simulated_cycle_observation(SimulatedOrderCycleScenario::AmbiguousResponse)
            },
            ..simulated_cycle_input(SimulatedOrderCycleScenario::AmbiguousResponse)
        };

        let report = measure_simulated_order_cycle(input).unwrap();

        assert_eq!(
            report.action,
            SimulatedOrderCycleAction::RevalidateBeforeNextAction
        );
        assert_eq!(report.target_state, BotState::Locked);
        assert!(!report.network_call_allowed);
    }

    #[test]
    fn rejects_simulated_order_cycle_without_order_build() {
        let input = SimulatedOrderCycleInput {
            observation: SimulatedOrderCycleObservation {
                order_built: false,
                ..simulated_cycle_observation(SimulatedOrderCycleScenario::FastResponse)
            },
            ..simulated_cycle_input(SimulatedOrderCycleScenario::FastResponse)
        };

        let error = measure_simulated_order_cycle(input).unwrap_err();

        assert_eq!(error, SimulatedOrderCycleError::OrderBuildMissing);
    }

    #[test]
    fn rejects_simulated_order_cycle_without_dry_run() {
        let input = SimulatedOrderCycleInput {
            observation: SimulatedOrderCycleObservation {
                dry_run_approved: false,
                ..simulated_cycle_observation(SimulatedOrderCycleScenario::FastResponse)
            },
            ..simulated_cycle_input(SimulatedOrderCycleScenario::FastResponse)
        };

        let error = measure_simulated_order_cycle(input).unwrap_err();

        assert_eq!(error, SimulatedOrderCycleError::DryRunMissing);
    }

    #[test]
    fn rejects_no_response_cycle_without_simulated_cancel() {
        let input = SimulatedOrderCycleInput {
            policy: SimulatedOrderCyclePolicy {
                max_total_cycle_ms: 500,
                ..SimulatedOrderCyclePolicy::DEFAULT_SAFE
            },
            observation: SimulatedOrderCycleObservation {
                scenario: SimulatedOrderCycleScenario::NoResponse,
                response_wait_ms: SimulatedOrderCyclePolicy::DEFAULT_SAFE.order_timeout_ms,
                simulated_cancel_completed: false,
                ..simulated_cycle_observation(SimulatedOrderCycleScenario::NoResponse)
            },
            ..simulated_cycle_input(SimulatedOrderCycleScenario::NoResponse)
        };

        let error = measure_simulated_order_cycle(input).unwrap_err();

        assert_eq!(error, SimulatedOrderCycleError::SimulatedCancelMissing);
    }

    #[test]
    fn rejects_simulated_order_cycle_when_reconciliation_is_too_slow() {
        let input = SimulatedOrderCycleInput {
            observation: SimulatedOrderCycleObservation {
                reconciliation_ms: SimulatedOrderCyclePolicy::DEFAULT_SAFE.max_reconciliation_ms
                    + 1,
                ..simulated_cycle_observation(SimulatedOrderCycleScenario::FastResponse)
            },
            ..simulated_cycle_input(SimulatedOrderCycleScenario::FastResponse)
        };

        let error = measure_simulated_order_cycle(input).unwrap_err();

        assert_eq!(error, SimulatedOrderCycleError::ReconciliationTooSlow);
    }

    #[test]
    fn rejects_simulated_order_cycle_when_policy_is_invalid() {
        let input = SimulatedOrderCycleInput {
            policy: SimulatedOrderCyclePolicy {
                max_total_cycle_ms: 0,
                ..SimulatedOrderCyclePolicy::DEFAULT_SAFE
            },
            ..simulated_cycle_input(SimulatedOrderCycleScenario::FastResponse)
        };

        let error = measure_simulated_order_cycle(input).unwrap_err();

        assert_eq!(error, SimulatedOrderCycleError::InvalidPolicy);
    }

    #[test]
    fn approves_complete_pre_flight_checklist_for_simulation_pilot() {
        let approval = validate_pre_flight_checklist(pre_flight_checklist()).unwrap();

        assert_eq!(approval.target_state, BotState::Ready);
        assert!(approval.pilot_start_allowed);
        assert!(!approval.live_trading_allowed);
        assert!(!approval.real_order_allowed);
        assert!(!approval.private_auth_allowed);
    }

    #[test]
    fn approves_complete_pre_flight_checklist_for_paper_trading_pilot() {
        let approval = validate_pre_flight_checklist(PreFlightChecklist {
            mode: OperationalMode::PaperTrading,
            ..pre_flight_checklist()
        })
        .unwrap();

        assert_eq!(approval.target_state, BotState::Ready);
        assert!(approval.pilot_start_allowed);
        assert!(!approval.real_order_allowed);
    }

    #[test]
    fn blocks_pre_flight_when_required_item_is_missing() {
        let error = validate_pre_flight_checklist(PreFlightChecklist {
            ntp_synchronized: false,
            ..pre_flight_checklist()
        })
        .unwrap_err();

        assert_eq!(
            error,
            PreFlightError::MissingItem {
                item: PreFlightItem::Ntp
            }
        );
        assert!(error.blocks_pilot_start());
        assert_eq!(error.target_state(), BotState::Locked);
    }

    #[test]
    fn blocks_pre_flight_when_required_item_is_invalid() {
        let error = validate_pre_flight_checklist(PreFlightChecklist {
            market_open: false,
            ..pre_flight_checklist()
        })
        .unwrap_err();

        assert_eq!(
            error,
            PreFlightError::InvalidItem {
                item: PreFlightItem::MarketOpen
            }
        );
        assert!(error.blocks_pilot_start());
    }

    #[test]
    fn blocks_pre_flight_when_live_trading_is_requested() {
        let error = validate_pre_flight_checklist(PreFlightChecklist {
            mode: OperationalMode::LiveTrading,
            ..pre_flight_checklist()
        })
        .unwrap_err();

        assert_eq!(error, PreFlightError::LiveTradingBlocked);
        assert_eq!(error.target_state(), BotState::Locked);
    }

    #[test]
    fn blocks_pre_flight_when_real_order_flag_is_enabled() {
        let error = validate_pre_flight_checklist(PreFlightChecklist {
            feature_flags: FeatureFlags {
                enable_real_orders: true,
                ..FeatureFlags::DEFAULT_SAFE
            },
            ..pre_flight_checklist()
        })
        .unwrap_err();

        assert_eq!(
            error,
            PreFlightError::InvalidItem {
                item: PreFlightItem::FeatureFlags
            }
        );
    }

    #[test]
    fn blocks_pre_flight_when_private_key_is_present() {
        let error = validate_pre_flight_checklist(PreFlightChecklist {
            private_key_present: true,
            ..pre_flight_checklist()
        })
        .unwrap_err();

        assert_eq!(error, PreFlightError::UnsafeSecretMaterialPresent);
        assert!(error.blocks_pilot_start());
    }

    #[test]
    fn approves_simulation_pilot_without_real_surfaces() {
        let report = execute_simulation_pilot(simulation_pilot_input()).unwrap();

        assert_eq!(report.target_state, BotState::Monitoring);
        assert_eq!(report.signals_evaluated, 12);
        assert_eq!(report.risk_checks_completed, 12);
        assert_eq!(report.simulated_executions_completed, 1);
        assert_eq!(report.total_cycle_ms, 50);
        assert!(report.logs_captured);
        assert!(report.metrics_captured);
        assert!(!report.real_order_attempted);
        assert!(!report.private_auth_used);
        assert!(!report.promotion_to_paper_trading_allowed);
    }

    #[test]
    fn blocks_simulation_pilot_when_mode_is_not_simulation() {
        let error = execute_simulation_pilot(SimulationPilotInput {
            pre_flight: PreFlightChecklist {
                mode: OperationalMode::PaperTrading,
                ..pre_flight_checklist()
            },
            ..simulation_pilot_input()
        })
        .unwrap_err();

        assert_eq!(error, SimulationPilotError::InvalidMode);
        assert_eq!(error.target_state(), BotState::Locked);
        assert!(error.blocks_paper_trading_promotion());
    }

    #[test]
    fn blocks_simulation_pilot_when_pre_flight_fails() {
        let error = execute_simulation_pilot(SimulationPilotInput {
            pre_flight: PreFlightChecklist {
                kill_switch_ready: false,
                ..pre_flight_checklist()
            },
            ..simulation_pilot_input()
        })
        .unwrap_err();

        assert_eq!(
            error,
            SimulationPilotError::PreFlightRejected(PreFlightError::MissingItem {
                item: PreFlightItem::KillSwitch
            })
        );
    }

    #[test]
    fn blocks_simulation_pilot_without_logs_or_metrics() {
        let error = execute_simulation_pilot(SimulationPilotInput {
            logs_captured: false,
            ..simulation_pilot_input()
        })
        .unwrap_err();

        assert_eq!(error, SimulationPilotError::LogsMissing);

        let error = execute_simulation_pilot(SimulationPilotInput {
            metrics_captured: false,
            ..simulation_pilot_input()
        })
        .unwrap_err();

        assert_eq!(error, SimulationPilotError::MetricsMissing);
    }

    #[test]
    fn blocks_simulation_pilot_without_signal_risk_or_simulated_execution() {
        let error = execute_simulation_pilot(SimulationPilotInput {
            signals_evaluated: 0,
            ..simulation_pilot_input()
        })
        .unwrap_err();

        assert_eq!(error, SimulationPilotError::NoSignalsEvaluated);

        let error = execute_simulation_pilot(SimulationPilotInput {
            risk_checks_completed: 0,
            ..simulation_pilot_input()
        })
        .unwrap_err();

        assert_eq!(error, SimulationPilotError::RiskChecksMissing);

        let error = execute_simulation_pilot(SimulationPilotInput {
            simulated_executions_completed: 0,
            ..simulation_pilot_input()
        })
        .unwrap_err();

        assert_eq!(error, SimulationPilotError::SimulatedExecutionMissing);
    }

    #[test]
    fn blocks_simulation_pilot_when_flow_or_cycle_fails() {
        let error = execute_simulation_pilot(SimulationPilotInput {
            flow: ControlledIntegrationFlowInput {
                mocked_api_available: false,
                ..flow_input()
            },
            ..simulation_pilot_input()
        })
        .unwrap_err();

        assert!(matches!(
            error,
            SimulationPilotError::FlowRejected(ControlledIntegrationFlowError::ApiMockUnavailable)
        ));

        let error = execute_simulation_pilot(SimulationPilotInput {
            order_cycle: SimulatedOrderCycleInput {
                observation: SimulatedOrderCycleObservation {
                    order_built: false,
                    ..simulated_cycle_observation(SimulatedOrderCycleScenario::FastResponse)
                },
                ..simulated_cycle_input(SimulatedOrderCycleScenario::FastResponse)
            },
            ..simulation_pilot_input()
        })
        .unwrap_err();

        assert_eq!(
            error,
            SimulationPilotError::OrderCycleRejected(SimulatedOrderCycleError::OrderBuildMissing)
        );
    }

    #[test]
    fn blocks_simulation_pilot_when_divergence_is_observed() {
        let error = execute_simulation_pilot(SimulationPilotInput {
            observed_divergences: 1,
            ..simulation_pilot_input()
        })
        .unwrap_err();

        assert_eq!(error, SimulationPilotError::DivergenceDetected);
        assert!(error.blocks_paper_trading_promotion());
    }

    #[test]
    fn approves_paper_trading_pilot_without_real_orders() {
        let report = execute_paper_trading_pilot(paper_trading_pilot_input()).unwrap();

        assert_eq!(report.target_state, BotState::Monitoring);
        assert!(report.public_read_only_data_observed);
        assert!(report.dry_run_completed);
        assert_eq!(report.risk_checks_completed, 12);
        assert_eq!(report.signals_from_read_only_data, 12);
        assert_eq!(report.total_cycle_ms, 50);
        assert!(report.reconciliation_completed);
        assert!(!report.real_order_attempted);
        assert!(!report.real_cancel_attempted);
        assert!(!report.private_auth_used);
        assert!(!report.live_trading_evaluation_allowed);
    }

    #[test]
    fn blocks_paper_trading_pilot_when_mode_is_not_paper_trading() {
        let error = execute_paper_trading_pilot(PaperTradingPilotInput {
            pre_flight: pre_flight_checklist(),
            ..paper_trading_pilot_input()
        })
        .unwrap_err();

        assert_eq!(error, PaperTradingPilotError::InvalidMode);
        assert_eq!(error.target_state(), BotState::Locked);
        assert!(error.blocks_live_trading_evaluation());
    }

    #[test]
    fn blocks_paper_trading_pilot_when_private_surface_is_used() {
        let error = execute_paper_trading_pilot(PaperTradingPilotInput {
            private_read_only_used: true,
            ..paper_trading_pilot_input()
        })
        .unwrap_err();

        assert_eq!(error, PaperTradingPilotError::PrivateReadOnlyBlocked);

        let error = execute_paper_trading_pilot(PaperTradingPilotInput {
            authenticated_user_channel_used: true,
            ..paper_trading_pilot_input()
        })
        .unwrap_err();

        assert_eq!(
            error,
            PaperTradingPilotError::AuthenticatedUserChannelBlocked
        );
    }

    #[test]
    fn blocks_paper_trading_pilot_when_read_only_or_dry_run_is_missing() {
        let error = execute_paper_trading_pilot(PaperTradingPilotInput {
            public_read_only_data_observed: false,
            ..paper_trading_pilot_input()
        })
        .unwrap_err();

        assert_eq!(error, PaperTradingPilotError::PublicReadOnlyMissing);

        let error = execute_paper_trading_pilot(PaperTradingPilotInput {
            dry_run_completed: false,
            ..paper_trading_pilot_input()
        })
        .unwrap_err();

        assert_eq!(error, PaperTradingPilotError::DryRunMissing);

        let error = execute_paper_trading_pilot(PaperTradingPilotInput {
            dry_run_audit_written: false,
            ..paper_trading_pilot_input()
        })
        .unwrap_err();

        assert_eq!(error, PaperTradingPilotError::DryRunAuditMissing);
    }

    #[test]
    fn blocks_paper_trading_pilot_when_risk_signal_latency_or_reconciliation_fails() {
        let error = execute_paper_trading_pilot(PaperTradingPilotInput {
            risk_checks_completed: 0,
            ..paper_trading_pilot_input()
        })
        .unwrap_err();

        assert_eq!(error, PaperTradingPilotError::RiskChecksMissing);

        let error = execute_paper_trading_pilot(PaperTradingPilotInput {
            signals_from_read_only_data: 0,
            ..paper_trading_pilot_input()
        })
        .unwrap_err();

        assert_eq!(error, PaperTradingPilotError::NoReadOnlySignals);

        let error = execute_paper_trading_pilot(PaperTradingPilotInput {
            latency_within_policy: false,
            ..paper_trading_pilot_input()
        })
        .unwrap_err();

        assert_eq!(error, PaperTradingPilotError::LatencyRejected);

        let error = execute_paper_trading_pilot(PaperTradingPilotInput {
            reconciliation_completed: false,
            ..paper_trading_pilot_input()
        })
        .unwrap_err();

        assert_eq!(error, PaperTradingPilotError::ReconciliationMissing);
    }

    #[test]
    fn blocks_paper_trading_pilot_when_real_order_or_cancel_is_attempted() {
        let error = execute_paper_trading_pilot(PaperTradingPilotInput {
            real_order_attempted: true,
            ..paper_trading_pilot_input()
        })
        .unwrap_err();

        assert_eq!(error, PaperTradingPilotError::RealOrderAttempted);

        let error = execute_paper_trading_pilot(PaperTradingPilotInput {
            real_cancel_attempted: true,
            ..paper_trading_pilot_input()
        })
        .unwrap_err();

        assert_eq!(error, PaperTradingPilotError::RealCancelAttempted);
    }

    #[test]
    fn blocks_paper_trading_pilot_when_order_cycle_fails_or_diverges() {
        let error = execute_paper_trading_pilot(PaperTradingPilotInput {
            order_cycle: SimulatedOrderCycleInput {
                observation: SimulatedOrderCycleObservation {
                    reconciliation_completed: false,
                    ..simulated_cycle_observation(SimulatedOrderCycleScenario::FastResponse)
                },
                ..simulated_cycle_input(SimulatedOrderCycleScenario::FastResponse)
            },
            ..paper_trading_pilot_input()
        })
        .unwrap_err();

        assert_eq!(
            error,
            PaperTradingPilotError::OrderCycleRejected(
                SimulatedOrderCycleError::ReconciliationMissing
            )
        );

        let error = execute_paper_trading_pilot(PaperTradingPilotInput {
            observed_divergences: 1,
            ..paper_trading_pilot_input()
        })
        .unwrap_err();

        assert_eq!(error, PaperTradingPilotError::DivergenceDetected);
        assert!(error.blocks_live_trading_evaluation());
    }
}
