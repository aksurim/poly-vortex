//! Execution engine crate.
//!
//! Boundary: execution path when future phases explicitly authorize it.
//! Real orders, live trading, and definitive heartbeat behavior remain blocked by project gates.

use core::fmt;

pub const PRICE_SCALE: u64 = 10_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrderSide {
    Buy,
    Sell,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrderTimeInForce {
    Gtc,
    Gtd,
    Fok,
    Fak,
}

impl OrderTimeInForce {
    pub const fn allows_post_only(self) -> bool {
        matches!(self, Self::Gtc | Self::Gtd)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MarketExecutionContext {
    pub market_open: bool,
    pub accepting_orders: bool,
    pub token_id_present: bool,
    pub tick_size_scaled: u64,
    pub min_order_size_scaled: u128,
    pub best_bid_price_scaled: Option<u64>,
    pub best_ask_price_scaled: Option<u64>,
    pub maker_fee_rate_bps: Option<u32>,
    pub taker_fee_rate_bps: Option<u32>,
    pub fees_enabled: bool,
    pub neg_risk: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AccountExecutionSnapshot {
    pub available_collateral_scaled: u128,
    pub available_shares_scaled: u128,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MakerPostOnlyOrderRequest {
    pub side: OrderSide,
    pub time_in_force: OrderTimeInForce,
    pub price_scaled: u64,
    pub size_scaled: u128,
    pub expiration_unix_seconds: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnsignedMakerPostOnlyOrder {
    pub side: OrderSide,
    pub time_in_force: OrderTimeInForce,
    pub post_only: bool,
    pub price_scaled: u64,
    pub size_scaled: u128,
    pub notional_scaled: u128,
    pub tick_size_scaled: u64,
    pub maker_fee_rate_bps: u32,
    pub taker_fee_rate_bps: u32,
    pub neg_risk: bool,
    pub expiration_unix_seconds: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MakerPostOnlyOrderError {
    MissingToken,
    MarketClosed,
    MarketNotAcceptingOrders,
    InvalidTickSize,
    InvalidPrice,
    PriceDoesNotRespectTickSize,
    InvalidOrderSize,
    OrderBelowMinimumSize,
    MissingFeeParameters,
    InvalidPostOnlyOrderType,
    PostOnlyWouldCrossBook,
    InsufficientCollateral,
    InsufficientShares,
    InvalidExpiration,
    ArithmeticOverflow,
}

impl MakerPostOnlyOrderError {
    pub const fn blocks_order(self) -> bool {
        true
    }
}

impl fmt::Display for MakerPostOnlyOrderError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingToken => formatter.write_str("maker post-only order token is missing"),
            Self::MarketClosed => formatter.write_str("maker post-only order market is closed"),
            Self::MarketNotAcceptingOrders => {
                formatter.write_str("maker post-only order market is not accepting orders")
            }
            Self::InvalidTickSize => {
                formatter.write_str("maker post-only order tick size is invalid")
            }
            Self::InvalidPrice => formatter.write_str("maker post-only order price is invalid"),
            Self::PriceDoesNotRespectTickSize => {
                formatter.write_str("maker post-only order price does not respect tick size")
            }
            Self::InvalidOrderSize => formatter.write_str("maker post-only order size is invalid"),
            Self::OrderBelowMinimumSize => {
                formatter.write_str("maker post-only order size is below market minimum")
            }
            Self::MissingFeeParameters => {
                formatter.write_str("maker post-only order fee parameters are missing")
            }
            Self::InvalidPostOnlyOrderType => {
                formatter.write_str("maker post-only order type is invalid")
            }
            Self::PostOnlyWouldCrossBook => {
                formatter.write_str("maker post-only order would cross the book")
            }
            Self::InsufficientCollateral => {
                formatter.write_str("maker post-only order has insufficient collateral")
            }
            Self::InsufficientShares => {
                formatter.write_str("maker post-only order has insufficient shares")
            }
            Self::InvalidExpiration => {
                formatter.write_str("maker post-only order expiration is invalid")
            }
            Self::ArithmeticOverflow => {
                formatter.write_str("maker post-only order arithmetic overflow")
            }
        }
    }
}

impl core::error::Error for MakerPostOnlyOrderError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DryRunOperationalMode {
    Simulation,
    PaperTrading,
    LiveTrading,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DryRunFeatureFlags {
    pub enable_live_trading: bool,
    pub enable_real_orders: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DryRunRiskSnapshot {
    pub approved: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DryRunLatencySnapshot {
    pub observed_latency_ms: u64,
    pub max_latency_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DryRunTimeoutSnapshot {
    pub planned_timeout_ms: u64,
    pub max_timeout_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DryRunAuditSnapshot {
    pub pre_execution_log_present: bool,
    pub correlation_id_present: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OrderDryRunInput {
    pub order: UnsignedMakerPostOnlyOrder,
    pub mode: DryRunOperationalMode,
    pub flags: DryRunFeatureFlags,
    pub risk: DryRunRiskSnapshot,
    pub market: MarketExecutionContext,
    pub latency: DryRunLatencySnapshot,
    pub timeout: DryRunTimeoutSnapshot,
    pub audit: DryRunAuditSnapshot,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OrderDryRunApproval {
    pub order: UnsignedMakerPostOnlyOrder,
    pub blocks_signature: bool,
    pub blocks_send: bool,
    pub observed_latency_ms: u64,
    pub planned_timeout_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrderDryRunError {
    LiveTradingBlocked,
    RealOrdersFlagEnabled,
    RiskRejected,
    MarketRejected,
    LatencyRejected,
    TimeoutRejected,
    AuditRejected,
    PayloadRejected,
}

impl OrderDryRunError {
    pub const fn blocks_signature_and_send(self) -> bool {
        true
    }
}

impl fmt::Display for OrderDryRunError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::LiveTradingBlocked => formatter.write_str("order dry-run blocks live trading"),
            Self::RealOrdersFlagEnabled => {
                formatter.write_str("order dry-run blocks real orders flag")
            }
            Self::RiskRejected => formatter.write_str("order dry-run risk check rejected"),
            Self::MarketRejected => formatter.write_str("order dry-run market check rejected"),
            Self::LatencyRejected => formatter.write_str("order dry-run latency check rejected"),
            Self::TimeoutRejected => formatter.write_str("order dry-run timeout check rejected"),
            Self::AuditRejected => formatter.write_str("order dry-run audit check rejected"),
            Self::PayloadRejected => formatter.write_str("order dry-run payload check rejected"),
        }
    }
}

impl core::error::Error for OrderDryRunError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrderSignatureType {
    Eoa,
    PolyProxy,
    GnosisSafe,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct L1AuthDomainSpec {
    pub version: u8,
    pub chain_id: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExchangeDomainSpec {
    pub version: u8,
    pub chain_id: u64,
    pub verifying_contract_present: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct V2OrderSigningPayloadSpec {
    pub timestamp_ms_present: bool,
    pub metadata_bytes32_present: bool,
    pub builder_bytes32_present: bool,
    pub removed_v1_fields_absent: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct L2CredentialPresence {
    pub poly_address_present: bool,
    pub api_key_present: bool,
    pub secret_present: bool,
    pub passphrase_present: bool,
}

impl L2CredentialPresence {
    pub const fn is_complete(self) -> bool {
        self.poly_address_present
            && self.api_key_present
            && self.secret_present
            && self.passphrase_present
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrivateKeyPolicy {
    Prohibited,
    AvailableForFutureAuthorizedSigner,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignatureCheck {
    NotGenerated,
    Invalid,
    Valid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum L1NonceCheck {
    NotApplicable,
    Missing,
    Reused,
    Fresh,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OrderSignatureAuthInput {
    pub dry_run: OrderDryRunApproval,
    pub signature_type: OrderSignatureType,
    pub private_key_policy: PrivateKeyPolicy,
    pub l1_domain: L1AuthDomainSpec,
    pub exchange_domain: ExchangeDomainSpec,
    pub payload: V2OrderSigningPayloadSpec,
    pub l2_credentials: L2CredentialPresence,
    pub signature_check: SignatureCheck,
    pub l1_nonce_check: L1NonceCheck,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OrderSignatureAuthGate {
    pub signature_type: OrderSignatureType,
    pub exchange_domain_version: u8,
    pub l1_auth_domain_version: u8,
    pub blocks_signing: bool,
    pub blocks_l2_auth: bool,
    pub blocks_send: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrderSignatureAuthError {
    DryRunStillBlocksSignature,
    PrivateKeyProhibited,
    MissingL2Credentials,
    InvalidL1AuthDomain,
    InvalidExchangeDomain,
    InvalidV2OrderPayload,
    MissingPrivateKey,
    InvalidSignature,
    NonceMissing,
    NonceAlreadyUsed,
}

impl OrderSignatureAuthError {
    pub const fn blocks_send(self) -> bool {
        true
    }
}

impl fmt::Display for OrderSignatureAuthError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DryRunStillBlocksSignature => {
                formatter.write_str("order signature auth blocked by dry-run gate")
            }
            Self::PrivateKeyProhibited => {
                formatter.write_str("order signature auth private key is prohibited")
            }
            Self::MissingL2Credentials => {
                formatter.write_str("order signature auth L2 credentials are missing")
            }
            Self::InvalidL1AuthDomain => {
                formatter.write_str("order signature auth L1 domain is invalid")
            }
            Self::InvalidExchangeDomain => {
                formatter.write_str("order signature auth exchange domain is invalid")
            }
            Self::InvalidV2OrderPayload => {
                formatter.write_str("order signature auth V2 payload is invalid")
            }
            Self::MissingPrivateKey => {
                formatter.write_str("order signature auth private key is missing")
            }
            Self::InvalidSignature => {
                formatter.write_str("order signature auth signature is invalid")
            }
            Self::NonceMissing => formatter.write_str("order signature auth nonce is missing"),
            Self::NonceAlreadyUsed => {
                formatter.write_str("order signature auth nonce was already used")
            }
        }
    }
}

impl core::error::Error for OrderSignatureAuthError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrderSubmissionEndpoint {
    ClobPostOrder,
    RelayerGasless,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrderSubmissionMode {
    Simulation,
    PaperTrading,
    LiveTrading,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OrderSubmissionFlags {
    pub enable_live_trading: bool,
    pub enable_real_orders: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OrderSubmissionPrerequisites {
    pub read_only_public_approved: bool,
    pub read_only_private_approved: bool,
    pub dry_run_approved: bool,
    pub formal_authorization: bool,
    pub blocker_001_resolved: bool,
    pub auth_blocker_001_resolved: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OrderSubmissionRetryPolicy {
    pub max_retry_attempts: u8,
    pub backoff_required: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OrderSubmissionInput {
    pub endpoint: OrderSubmissionEndpoint,
    pub mode: OrderSubmissionMode,
    pub flags: OrderSubmissionFlags,
    pub auth_gate: OrderSignatureAuthGate,
    pub prerequisites: OrderSubmissionPrerequisites,
    pub retry_policy: OrderSubmissionRetryPolicy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OrderSubmissionPlan {
    pub endpoint: OrderSubmissionEndpoint,
    pub network_call_allowed: bool,
    pub requires_post_send_revalidation: bool,
    pub max_retry_attempts: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrderSubmissionGateError {
    WrongEndpointForClobOrder,
    LiveTradingFlagDisabled,
    RealOrdersFlagDisabled,
    LiveTradingModeRequired,
    ReadOnlyNotApproved,
    DryRunNotApproved,
    SignatureAuthStillBlocksSend,
    FormalAuthorizationMissing,
    HeartbeatBlockerActive,
    PrivateClobAuthBlockerActive,
    InvalidRetryPolicy,
}

impl OrderSubmissionGateError {
    pub const fn blocks_send(self) -> bool {
        true
    }
}

impl fmt::Display for OrderSubmissionGateError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::WrongEndpointForClobOrder => {
                formatter.write_str("order submission must use CLOB POST /order")
            }
            Self::LiveTradingFlagDisabled => {
                formatter.write_str("order submission live trading flag is disabled")
            }
            Self::RealOrdersFlagDisabled => {
                formatter.write_str("order submission real orders flag is disabled")
            }
            Self::LiveTradingModeRequired => {
                formatter.write_str("order submission requires LIVE_TRADING mode")
            }
            Self::ReadOnlyNotApproved => {
                formatter.write_str("order submission read-only validation is not approved")
            }
            Self::DryRunNotApproved => {
                formatter.write_str("order submission dry-run is not approved")
            }
            Self::SignatureAuthStillBlocksSend => {
                formatter.write_str("order submission signature auth still blocks send")
            }
            Self::FormalAuthorizationMissing => {
                formatter.write_str("order submission formal authorization is missing")
            }
            Self::HeartbeatBlockerActive => {
                formatter.write_str("order submission heartbeat blocker is active")
            }
            Self::PrivateClobAuthBlockerActive => {
                formatter.write_str("order submission private CLOB auth blocker is active")
            }
            Self::InvalidRetryPolicy => {
                formatter.write_str("order submission retry policy is invalid")
            }
        }
    }
}

impl core::error::Error for OrderSubmissionGateError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrderSubmissionObservation {
    SuccessLive,
    SuccessMatched,
    SuccessDelayed,
    Rejected,
    Timeout,
    RateLimited429,
    Server5xx,
    Ambiguous,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrderSubmissionRecoveryAction {
    RevalidateOrderState,
    AbortAndLog,
    AbortAndRevalidate,
    BackoffAndRetryLimited,
    RevalidateBeforeAnyNextAction,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OrderSubmissionDecision {
    pub action: OrderSubmissionRecoveryAction,
    pub retry_allowed: bool,
    pub assumes_execution_success: bool,
    pub requires_open_orders_check: bool,
    pub requires_fills_check: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PostSendOrderStatus {
    Live,
    Matched,
    Canceled,
    Invalid,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PostSendValidationPolicy {
    pub max_pending_age_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PostSendOrderSnapshot {
    pub checked: bool,
    pub found: bool,
    pub status: PostSendOrderStatus,
    pub original_size_scaled: u128,
    pub size_matched_scaled: u128,
    pub present_in_open_orders: bool,
    pub age_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PostSendTradesSnapshot {
    pub checked: bool,
    pub confirmed_fill_size_scaled: u128,
    pub pending_fill_size_scaled: u128,
    pub failed_fill_size_scaled: u128,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PostSendPositionSnapshot {
    pub checked: bool,
    pub position_delta_scaled: u128,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PostSendValidationInput {
    pub submitted_order_size_scaled: u128,
    pub submission_decision: OrderSubmissionDecision,
    pub response_delayed: bool,
    pub order: PostSendOrderSnapshot,
    pub trades: PostSendTradesSnapshot,
    pub position: PostSendPositionSnapshot,
    pub policy: PostSendValidationPolicy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PostSendValidationAction {
    NoFillKeepMonitoring,
    PartialFillCancelRemainderAndReconcile,
    FullFillReconcilePosition,
    DelayedResponseRevalidateLater,
    HangingOrderRequiresCancelPlan,
    DivergenceRequiresLock,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PostSendValidationResult {
    pub action: PostSendValidationAction,
    pub filled_size_scaled: u128,
    pub remaining_size_scaled: u128,
    pub cancel_plan_required: bool,
    pub position_reconciliation_required: bool,
    pub assumes_execution_success: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PostSendValidationError {
    InvalidPolicy,
    InvalidSubmittedOrderSize,
    SubmissionDidNotRequireRevalidation,
    MissingOrderCheck,
    MissingTradesCheck,
    MissingPositionCheck,
    InconsistentOrderSize,
    InconsistentFillState,
}

impl PostSendValidationError {
    pub const fn blocks_next_action(self) -> bool {
        true
    }
}

impl fmt::Display for PostSendValidationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPolicy => formatter.write_str("post-send validation policy is invalid"),
            Self::InvalidSubmittedOrderSize => {
                formatter.write_str("post-send validation submitted order size is invalid")
            }
            Self::SubmissionDidNotRequireRevalidation => {
                formatter.write_str("post-send validation requires submission revalidation gates")
            }
            Self::MissingOrderCheck => {
                formatter.write_str("post-send validation order check is missing")
            }
            Self::MissingTradesCheck => {
                formatter.write_str("post-send validation trades check is missing")
            }
            Self::MissingPositionCheck => {
                formatter.write_str("post-send validation position check is missing")
            }
            Self::InconsistentOrderSize => {
                formatter.write_str("post-send validation order size is inconsistent")
            }
            Self::InconsistentFillState => {
                formatter.write_str("post-send validation fill state is inconsistent")
            }
        }
    }
}

impl core::error::Error for PostSendValidationError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrderCancelReason {
    Timeout,
    KillSwitch,
    CycleEnd,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrderCancelEndpoint {
    ClobDeleteOrder,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrderCancelMode {
    Simulation,
    PaperTrading,
    LiveTrading,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OrderCancelFlags {
    pub enable_live_trading: bool,
    pub enable_real_orders: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OrderCancelPrerequisites {
    pub read_only_private_approved: bool,
    pub dry_run_approved: bool,
    pub post_send_validation_completed: bool,
    pub formal_authorization: bool,
    pub blocker_001_resolved: bool,
    pub auth_blocker_001_resolved: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OrderCancelTarget {
    pub order_id_present: bool,
    pub original_size_scaled: u128,
    pub filled_size_scaled: u128,
    pub found_in_open_orders: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OrderCancelInput {
    pub endpoint: OrderCancelEndpoint,
    pub reason: OrderCancelReason,
    pub mode: OrderCancelMode,
    pub flags: OrderCancelFlags,
    pub auth_gate: OrderSignatureAuthGate,
    pub prerequisites: OrderCancelPrerequisites,
    pub target: OrderCancelTarget,
    pub retry_policy: OrderSubmissionRetryPolicy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OrderCancelPlan {
    pub endpoint: OrderCancelEndpoint,
    pub reason: OrderCancelReason,
    pub best_effort: bool,
    pub network_call_allowed: bool,
    pub requires_open_orders_revalidation: bool,
    pub requires_fills_reconciliation: bool,
    pub cancel_remaining_size_scaled: u128,
    pub max_retry_attempts: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrderCancelGateError {
    MissingOrderId,
    InvalidOrderSize,
    OrderAlreadyFullyFilled,
    OrderNotOpen,
    LiveTradingFlagDisabled,
    RealOrdersFlagDisabled,
    LiveTradingModeRequired,
    PrivateReadOnlyNotApproved,
    DryRunNotApproved,
    PostSendValidationMissing,
    SignatureAuthStillBlocksCancel,
    FormalAuthorizationMissing,
    HeartbeatBlockerActive,
    PrivateClobAuthBlockerActive,
    InvalidRetryPolicy,
}

impl OrderCancelGateError {
    pub const fn blocks_cancel(self) -> bool {
        true
    }
}

impl fmt::Display for OrderCancelGateError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingOrderId => formatter.write_str("order cancel order ID is missing"),
            Self::InvalidOrderSize => formatter.write_str("order cancel size state is invalid"),
            Self::OrderAlreadyFullyFilled => {
                formatter.write_str("order cancel target is already fully filled")
            }
            Self::OrderNotOpen => formatter.write_str("order cancel target is not open"),
            Self::LiveTradingFlagDisabled => {
                formatter.write_str("order cancel live trading flag is disabled")
            }
            Self::RealOrdersFlagDisabled => {
                formatter.write_str("order cancel real orders flag is disabled")
            }
            Self::LiveTradingModeRequired => {
                formatter.write_str("order cancel requires LIVE_TRADING mode")
            }
            Self::PrivateReadOnlyNotApproved => {
                formatter.write_str("order cancel private read-only validation is not approved")
            }
            Self::DryRunNotApproved => formatter.write_str("order cancel dry-run is not approved"),
            Self::PostSendValidationMissing => {
                formatter.write_str("order cancel post-send validation is missing")
            }
            Self::SignatureAuthStillBlocksCancel => {
                formatter.write_str("order cancel signature auth still blocks cancel")
            }
            Self::FormalAuthorizationMissing => {
                formatter.write_str("order cancel formal authorization is missing")
            }
            Self::HeartbeatBlockerActive => {
                formatter.write_str("order cancel heartbeat blocker is active")
            }
            Self::PrivateClobAuthBlockerActive => {
                formatter.write_str("order cancel private CLOB auth blocker is active")
            }
            Self::InvalidRetryPolicy => formatter.write_str("order cancel retry policy is invalid"),
        }
    }
}

impl core::error::Error for OrderCancelGateError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrderCancelObservation {
    Canceled,
    NotCanceled,
    AlreadyFilled,
    NotFound,
    ApiError,
    Timeout,
    Ambiguous,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrderCancelRecoveryAction {
    RevalidateOpenOrders,
    AbortAndRevalidate,
    ReconcileAsAlreadyFilled,
    RetryLimitedWithBackoff,
    RevalidateBeforeAnyNextAction,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OrderCancelDecision {
    pub action: OrderCancelRecoveryAction,
    pub retry_allowed: bool,
    pub assumes_cancel_success: bool,
    pub requires_open_orders_check: bool,
    pub requires_fills_check: bool,
}

pub fn build_unsigned_maker_post_only_order(
    request: MakerPostOnlyOrderRequest,
    market: MarketExecutionContext,
    account: AccountExecutionSnapshot,
    current_unix_seconds: u64,
) -> Result<UnsignedMakerPostOnlyOrder, MakerPostOnlyOrderError> {
    if !market.token_id_present {
        return Err(MakerPostOnlyOrderError::MissingToken);
    }

    if !market.market_open {
        return Err(MakerPostOnlyOrderError::MarketClosed);
    }

    if !market.accepting_orders {
        return Err(MakerPostOnlyOrderError::MarketNotAcceptingOrders);
    }

    if !is_supported_tick_size(market.tick_size_scaled) {
        return Err(MakerPostOnlyOrderError::InvalidTickSize);
    }

    if request.price_scaled == 0 || request.price_scaled >= PRICE_SCALE {
        return Err(MakerPostOnlyOrderError::InvalidPrice);
    }

    if !request.price_scaled.is_multiple_of(market.tick_size_scaled) {
        return Err(MakerPostOnlyOrderError::PriceDoesNotRespectTickSize);
    }

    if request.size_scaled == 0 {
        return Err(MakerPostOnlyOrderError::InvalidOrderSize);
    }

    if request.size_scaled < market.min_order_size_scaled {
        return Err(MakerPostOnlyOrderError::OrderBelowMinimumSize);
    }

    let Some(maker_fee_rate_bps) = market.maker_fee_rate_bps else {
        return Err(MakerPostOnlyOrderError::MissingFeeParameters);
    };

    let Some(taker_fee_rate_bps) = market.taker_fee_rate_bps else {
        return Err(MakerPostOnlyOrderError::MissingFeeParameters);
    };

    if !request.time_in_force.allows_post_only() {
        return Err(MakerPostOnlyOrderError::InvalidPostOnlyOrderType);
    }

    if post_only_would_cross_book(request, market) {
        return Err(MakerPostOnlyOrderError::PostOnlyWouldCrossBook);
    }

    if let Some(expiration) = request.expiration_unix_seconds {
        if request.time_in_force != OrderTimeInForce::Gtd || expiration <= current_unix_seconds + 60
        {
            return Err(MakerPostOnlyOrderError::InvalidExpiration);
        }
    }

    if request.time_in_force == OrderTimeInForce::Gtd && request.expiration_unix_seconds.is_none() {
        return Err(MakerPostOnlyOrderError::InvalidExpiration);
    }

    if request.time_in_force == OrderTimeInForce::Gtc && request.expiration_unix_seconds.is_some() {
        return Err(MakerPostOnlyOrderError::InvalidExpiration);
    }

    let notional_scaled = request
        .size_scaled
        .checked_mul(request.price_scaled as u128)
        .ok_or(MakerPostOnlyOrderError::ArithmeticOverflow)?
        .checked_div(PRICE_SCALE as u128)
        .ok_or(MakerPostOnlyOrderError::ArithmeticOverflow)?;

    match request.side {
        OrderSide::Buy if notional_scaled > account.available_collateral_scaled => {
            return Err(MakerPostOnlyOrderError::InsufficientCollateral);
        }
        OrderSide::Sell if request.size_scaled > account.available_shares_scaled => {
            return Err(MakerPostOnlyOrderError::InsufficientShares);
        }
        OrderSide::Buy | OrderSide::Sell => {}
    }

    Ok(UnsignedMakerPostOnlyOrder {
        side: request.side,
        time_in_force: request.time_in_force,
        post_only: true,
        price_scaled: request.price_scaled,
        size_scaled: request.size_scaled,
        notional_scaled,
        tick_size_scaled: market.tick_size_scaled,
        maker_fee_rate_bps,
        taker_fee_rate_bps,
        neg_risk: market.neg_risk,
        expiration_unix_seconds: request.expiration_unix_seconds,
    })
}

pub fn define_order_submission_plan(
    input: OrderSubmissionInput,
) -> Result<OrderSubmissionPlan, OrderSubmissionGateError> {
    if input.endpoint != OrderSubmissionEndpoint::ClobPostOrder {
        return Err(OrderSubmissionGateError::WrongEndpointForClobOrder);
    }

    if !input.flags.enable_live_trading {
        return Err(OrderSubmissionGateError::LiveTradingFlagDisabled);
    }

    if !input.flags.enable_real_orders {
        return Err(OrderSubmissionGateError::RealOrdersFlagDisabled);
    }

    if input.mode != OrderSubmissionMode::LiveTrading {
        return Err(OrderSubmissionGateError::LiveTradingModeRequired);
    }

    if !input.prerequisites.read_only_public_approved
        || !input.prerequisites.read_only_private_approved
    {
        return Err(OrderSubmissionGateError::ReadOnlyNotApproved);
    }

    if !input.prerequisites.dry_run_approved {
        return Err(OrderSubmissionGateError::DryRunNotApproved);
    }

    if input.auth_gate.blocks_signing
        || input.auth_gate.blocks_l2_auth
        || input.auth_gate.blocks_send
    {
        return Err(OrderSubmissionGateError::SignatureAuthStillBlocksSend);
    }

    if !input.prerequisites.formal_authorization {
        return Err(OrderSubmissionGateError::FormalAuthorizationMissing);
    }

    if !input.prerequisites.blocker_001_resolved {
        return Err(OrderSubmissionGateError::HeartbeatBlockerActive);
    }

    if !input.prerequisites.auth_blocker_001_resolved {
        return Err(OrderSubmissionGateError::PrivateClobAuthBlockerActive);
    }

    if input.retry_policy.max_retry_attempts == 0 || !input.retry_policy.backoff_required {
        return Err(OrderSubmissionGateError::InvalidRetryPolicy);
    }

    Ok(OrderSubmissionPlan {
        endpoint: input.endpoint,
        network_call_allowed: true,
        requires_post_send_revalidation: true,
        max_retry_attempts: input.retry_policy.max_retry_attempts,
    })
}

pub fn classify_order_submission_observation(
    observation: OrderSubmissionObservation,
    retry_policy: OrderSubmissionRetryPolicy,
) -> Result<OrderSubmissionDecision, OrderSubmissionGateError> {
    if retry_policy.max_retry_attempts == 0 || !retry_policy.backoff_required {
        return Err(OrderSubmissionGateError::InvalidRetryPolicy);
    }

    let decision = match observation {
        OrderSubmissionObservation::SuccessLive
        | OrderSubmissionObservation::SuccessMatched
        | OrderSubmissionObservation::SuccessDelayed => OrderSubmissionDecision {
            action: OrderSubmissionRecoveryAction::RevalidateOrderState,
            retry_allowed: false,
            assumes_execution_success: false,
            requires_open_orders_check: true,
            requires_fills_check: true,
        },
        OrderSubmissionObservation::Rejected => OrderSubmissionDecision {
            action: OrderSubmissionRecoveryAction::AbortAndLog,
            retry_allowed: false,
            assumes_execution_success: false,
            requires_open_orders_check: false,
            requires_fills_check: false,
        },
        OrderSubmissionObservation::Timeout => OrderSubmissionDecision {
            action: OrderSubmissionRecoveryAction::AbortAndRevalidate,
            retry_allowed: false,
            assumes_execution_success: false,
            requires_open_orders_check: true,
            requires_fills_check: true,
        },
        OrderSubmissionObservation::RateLimited429 | OrderSubmissionObservation::Server5xx => {
            OrderSubmissionDecision {
                action: OrderSubmissionRecoveryAction::BackoffAndRetryLimited,
                retry_allowed: true,
                assumes_execution_success: false,
                requires_open_orders_check: true,
                requires_fills_check: true,
            }
        }
        OrderSubmissionObservation::Ambiguous => OrderSubmissionDecision {
            action: OrderSubmissionRecoveryAction::RevalidateBeforeAnyNextAction,
            retry_allowed: false,
            assumes_execution_success: false,
            requires_open_orders_check: true,
            requires_fills_check: true,
        },
    };

    Ok(decision)
}

pub fn validate_post_send_order_state(
    input: PostSendValidationInput,
) -> Result<PostSendValidationResult, PostSendValidationError> {
    if input.policy.max_pending_age_ms == 0 {
        return Err(PostSendValidationError::InvalidPolicy);
    }

    if input.submitted_order_size_scaled == 0 {
        return Err(PostSendValidationError::InvalidSubmittedOrderSize);
    }

    if input.submission_decision.assumes_execution_success
        || !input.submission_decision.requires_open_orders_check
        || !input.submission_decision.requires_fills_check
    {
        return Err(PostSendValidationError::SubmissionDidNotRequireRevalidation);
    }

    if !input.order.checked {
        return Err(PostSendValidationError::MissingOrderCheck);
    }

    if !input.trades.checked {
        return Err(PostSendValidationError::MissingTradesCheck);
    }

    if !input.position.checked {
        return Err(PostSendValidationError::MissingPositionCheck);
    }

    if input.order.original_size_scaled != input.submitted_order_size_scaled {
        return Err(PostSendValidationError::InconsistentOrderSize);
    }

    let filled_size_scaled = input
        .order
        .size_matched_scaled
        .max(input.trades.confirmed_fill_size_scaled);
    let total_known_fill_size_scaled = filled_size_scaled
        .checked_add(input.trades.pending_fill_size_scaled)
        .and_then(|value| value.checked_add(input.trades.failed_fill_size_scaled))
        .ok_or(PostSendValidationError::InconsistentFillState)?;

    if total_known_fill_size_scaled > input.submitted_order_size_scaled {
        return Err(PostSendValidationError::InconsistentFillState);
    }

    if input.position.position_delta_scaled > filled_size_scaled {
        return Err(PostSendValidationError::InconsistentFillState);
    }

    let remaining_size_scaled = input
        .submitted_order_size_scaled
        .checked_sub(filled_size_scaled)
        .ok_or(PostSendValidationError::InconsistentFillState)?;

    if input.response_delayed || input.trades.pending_fill_size_scaled > 0 {
        return Ok(PostSendValidationResult {
            action: PostSendValidationAction::DelayedResponseRevalidateLater,
            filled_size_scaled,
            remaining_size_scaled,
            cancel_plan_required: false,
            position_reconciliation_required: true,
            assumes_execution_success: false,
        });
    }

    if !input.order.found
        || input.order.status == PostSendOrderStatus::Unknown
        || input.trades.failed_fill_size_scaled > 0
        || input.position.position_delta_scaled != filled_size_scaled
    {
        return Ok(PostSendValidationResult {
            action: PostSendValidationAction::DivergenceRequiresLock,
            filled_size_scaled,
            remaining_size_scaled,
            cancel_plan_required: false,
            position_reconciliation_required: true,
            assumes_execution_success: false,
        });
    }

    if input.order.present_in_open_orders && input.order.age_ms > input.policy.max_pending_age_ms {
        return Ok(PostSendValidationResult {
            action: PostSendValidationAction::HangingOrderRequiresCancelPlan,
            filled_size_scaled,
            remaining_size_scaled,
            cancel_plan_required: true,
            position_reconciliation_required: true,
            assumes_execution_success: false,
        });
    }

    if filled_size_scaled == 0 && input.order.present_in_open_orders {
        return Ok(PostSendValidationResult {
            action: PostSendValidationAction::NoFillKeepMonitoring,
            filled_size_scaled,
            remaining_size_scaled,
            cancel_plan_required: false,
            position_reconciliation_required: false,
            assumes_execution_success: false,
        });
    }

    if filled_size_scaled < input.submitted_order_size_scaled {
        return Ok(PostSendValidationResult {
            action: PostSendValidationAction::PartialFillCancelRemainderAndReconcile,
            filled_size_scaled,
            remaining_size_scaled,
            cancel_plan_required: input.order.present_in_open_orders,
            position_reconciliation_required: true,
            assumes_execution_success: false,
        });
    }

    Ok(PostSendValidationResult {
        action: PostSendValidationAction::FullFillReconcilePosition,
        filled_size_scaled,
        remaining_size_scaled,
        cancel_plan_required: false,
        position_reconciliation_required: true,
        assumes_execution_success: false,
    })
}

pub fn define_order_cancel_plan(
    input: OrderCancelInput,
) -> Result<OrderCancelPlan, OrderCancelGateError> {
    if !input.target.order_id_present {
        return Err(OrderCancelGateError::MissingOrderId);
    }

    if input.target.original_size_scaled == 0
        || input.target.filled_size_scaled > input.target.original_size_scaled
    {
        return Err(OrderCancelGateError::InvalidOrderSize);
    }

    if input.target.filled_size_scaled == input.target.original_size_scaled {
        return Err(OrderCancelGateError::OrderAlreadyFullyFilled);
    }

    if !input.target.found_in_open_orders {
        return Err(OrderCancelGateError::OrderNotOpen);
    }

    if !input.flags.enable_live_trading {
        return Err(OrderCancelGateError::LiveTradingFlagDisabled);
    }

    if !input.flags.enable_real_orders {
        return Err(OrderCancelGateError::RealOrdersFlagDisabled);
    }

    if input.mode != OrderCancelMode::LiveTrading {
        return Err(OrderCancelGateError::LiveTradingModeRequired);
    }

    if !input.prerequisites.read_only_private_approved {
        return Err(OrderCancelGateError::PrivateReadOnlyNotApproved);
    }

    if !input.prerequisites.dry_run_approved {
        return Err(OrderCancelGateError::DryRunNotApproved);
    }

    if !input.prerequisites.post_send_validation_completed {
        return Err(OrderCancelGateError::PostSendValidationMissing);
    }

    if input.auth_gate.blocks_signing
        || input.auth_gate.blocks_l2_auth
        || input.auth_gate.blocks_send
    {
        return Err(OrderCancelGateError::SignatureAuthStillBlocksCancel);
    }

    if !input.prerequisites.formal_authorization {
        return Err(OrderCancelGateError::FormalAuthorizationMissing);
    }

    if !input.prerequisites.blocker_001_resolved {
        return Err(OrderCancelGateError::HeartbeatBlockerActive);
    }

    if !input.prerequisites.auth_blocker_001_resolved {
        return Err(OrderCancelGateError::PrivateClobAuthBlockerActive);
    }

    if input.retry_policy.max_retry_attempts == 0 || !input.retry_policy.backoff_required {
        return Err(OrderCancelGateError::InvalidRetryPolicy);
    }

    Ok(OrderCancelPlan {
        endpoint: input.endpoint,
        reason: input.reason,
        best_effort: true,
        network_call_allowed: true,
        requires_open_orders_revalidation: true,
        requires_fills_reconciliation: true,
        cancel_remaining_size_scaled: input
            .target
            .original_size_scaled
            .checked_sub(input.target.filled_size_scaled)
            .ok_or(OrderCancelGateError::InvalidOrderSize)?,
        max_retry_attempts: input.retry_policy.max_retry_attempts,
    })
}

pub fn classify_order_cancel_observation(
    observation: OrderCancelObservation,
    retry_policy: OrderSubmissionRetryPolicy,
) -> Result<OrderCancelDecision, OrderCancelGateError> {
    if retry_policy.max_retry_attempts == 0 || !retry_policy.backoff_required {
        return Err(OrderCancelGateError::InvalidRetryPolicy);
    }

    let decision = match observation {
        OrderCancelObservation::Canceled => OrderCancelDecision {
            action: OrderCancelRecoveryAction::RevalidateOpenOrders,
            retry_allowed: false,
            assumes_cancel_success: false,
            requires_open_orders_check: true,
            requires_fills_check: true,
        },
        OrderCancelObservation::NotCanceled => OrderCancelDecision {
            action: OrderCancelRecoveryAction::AbortAndRevalidate,
            retry_allowed: false,
            assumes_cancel_success: false,
            requires_open_orders_check: true,
            requires_fills_check: true,
        },
        OrderCancelObservation::AlreadyFilled => OrderCancelDecision {
            action: OrderCancelRecoveryAction::ReconcileAsAlreadyFilled,
            retry_allowed: false,
            assumes_cancel_success: false,
            requires_open_orders_check: true,
            requires_fills_check: true,
        },
        OrderCancelObservation::ApiError | OrderCancelObservation::Timeout => OrderCancelDecision {
            action: OrderCancelRecoveryAction::RetryLimitedWithBackoff,
            retry_allowed: true,
            assumes_cancel_success: false,
            requires_open_orders_check: true,
            requires_fills_check: true,
        },
        OrderCancelObservation::NotFound | OrderCancelObservation::Ambiguous => {
            OrderCancelDecision {
                action: OrderCancelRecoveryAction::RevalidateBeforeAnyNextAction,
                retry_allowed: false,
                assumes_cancel_success: false,
                requires_open_orders_check: true,
                requires_fills_check: true,
            }
        }
    };

    Ok(decision)
}

pub fn validate_order_signature_authentication(
    input: OrderSignatureAuthInput,
) -> Result<OrderSignatureAuthGate, OrderSignatureAuthError> {
    if input.dry_run.blocks_signature || input.dry_run.blocks_send {
        return Err(OrderSignatureAuthError::DryRunStillBlocksSignature);
    }

    if input.private_key_policy == PrivateKeyPolicy::Prohibited {
        return Err(OrderSignatureAuthError::PrivateKeyProhibited);
    }

    if !input.l2_credentials.is_complete() {
        return Err(OrderSignatureAuthError::MissingL2Credentials);
    }

    if input.l1_domain.version != 1 || input.l1_domain.chain_id != 137 {
        return Err(OrderSignatureAuthError::InvalidL1AuthDomain);
    }

    if input.exchange_domain.version != 2
        || input.exchange_domain.chain_id != 137
        || !input.exchange_domain.verifying_contract_present
    {
        return Err(OrderSignatureAuthError::InvalidExchangeDomain);
    }

    if !input.payload.timestamp_ms_present
        || !input.payload.metadata_bytes32_present
        || !input.payload.builder_bytes32_present
        || !input.payload.removed_v1_fields_absent
    {
        return Err(OrderSignatureAuthError::InvalidV2OrderPayload);
    }

    match input.l1_nonce_check {
        L1NonceCheck::NotApplicable | L1NonceCheck::Fresh => {}
        L1NonceCheck::Missing => return Err(OrderSignatureAuthError::NonceMissing),
        L1NonceCheck::Reused => return Err(OrderSignatureAuthError::NonceAlreadyUsed),
    }

    match input.signature_check {
        SignatureCheck::NotGenerated => return Err(OrderSignatureAuthError::MissingPrivateKey),
        SignatureCheck::Invalid => return Err(OrderSignatureAuthError::InvalidSignature),
        SignatureCheck::Valid => {}
    }

    Ok(OrderSignatureAuthGate {
        signature_type: input.signature_type,
        exchange_domain_version: input.exchange_domain.version,
        l1_auth_domain_version: input.l1_domain.version,
        blocks_signing: false,
        blocks_l2_auth: false,
        blocks_send: true,
    })
}

pub fn execute_order_dry_run(
    input: OrderDryRunInput,
) -> Result<OrderDryRunApproval, OrderDryRunError> {
    match input.mode {
        DryRunOperationalMode::Simulation | DryRunOperationalMode::PaperTrading => {}
        DryRunOperationalMode::LiveTrading => return Err(OrderDryRunError::LiveTradingBlocked),
    }

    if input.flags.enable_live_trading {
        return Err(OrderDryRunError::LiveTradingBlocked);
    }

    if input.flags.enable_real_orders {
        return Err(OrderDryRunError::RealOrdersFlagEnabled);
    }

    if !input.risk.approved {
        return Err(OrderDryRunError::RiskRejected);
    }

    if !input.market.token_id_present || !input.market.market_open || !input.market.accepting_orders
    {
        return Err(OrderDryRunError::MarketRejected);
    }

    if input.order.tick_size_scaled != input.market.tick_size_scaled
        || input.market.maker_fee_rate_bps.is_none()
        || input.market.taker_fee_rate_bps.is_none()
    {
        return Err(OrderDryRunError::MarketRejected);
    }

    if input.latency.max_latency_ms == 0
        || input.latency.observed_latency_ms > input.latency.max_latency_ms
    {
        return Err(OrderDryRunError::LatencyRejected);
    }

    if input.timeout.planned_timeout_ms == 0
        || input.timeout.max_timeout_ms == 0
        || input.timeout.planned_timeout_ms > input.timeout.max_timeout_ms
    {
        return Err(OrderDryRunError::TimeoutRejected);
    }

    if !input.audit.pre_execution_log_present || !input.audit.correlation_id_present {
        return Err(OrderDryRunError::AuditRejected);
    }

    if !input.order.post_only
        || !input.order.time_in_force.allows_post_only()
        || input.order.price_scaled == 0
        || input.order.price_scaled >= PRICE_SCALE
        || input.order.size_scaled == 0
        || input.order.tick_size_scaled == 0
        || !input
            .order
            .price_scaled
            .is_multiple_of(input.order.tick_size_scaled)
    {
        return Err(OrderDryRunError::PayloadRejected);
    }

    Ok(OrderDryRunApproval {
        order: input.order,
        blocks_signature: true,
        blocks_send: true,
        observed_latency_ms: input.latency.observed_latency_ms,
        planned_timeout_ms: input.timeout.planned_timeout_ms,
    })
}

pub const fn is_supported_tick_size(tick_size_scaled: u64) -> bool {
    matches!(tick_size_scaled, 1 | 10 | 100 | 1_000)
}

fn post_only_would_cross_book(
    request: MakerPostOnlyOrderRequest,
    market: MarketExecutionContext,
) -> bool {
    match request.side {
        OrderSide::Buy => market
            .best_ask_price_scaled
            .is_some_and(|best_ask| request.price_scaled >= best_ask),
        OrderSide::Sell => market
            .best_bid_price_scaled
            .is_some_and(|best_bid| request.price_scaled <= best_bid),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn market() -> MarketExecutionContext {
        MarketExecutionContext {
            market_open: true,
            accepting_orders: true,
            token_id_present: true,
            tick_size_scaled: 100,
            min_order_size_scaled: 500,
            best_bid_price_scaled: Some(4_900),
            best_ask_price_scaled: Some(5_100),
            maker_fee_rate_bps: Some(0),
            taker_fee_rate_bps: Some(8),
            fees_enabled: true,
            neg_risk: false,
        }
    }

    fn account() -> AccountExecutionSnapshot {
        AccountExecutionSnapshot {
            available_collateral_scaled: 10_000,
            available_shares_scaled: 2_000,
        }
    }

    fn buy_request() -> MakerPostOnlyOrderRequest {
        MakerPostOnlyOrderRequest {
            side: OrderSide::Buy,
            time_in_force: OrderTimeInForce::Gtc,
            price_scaled: 5_000,
            size_scaled: 1_000,
            expiration_unix_seconds: None,
        }
    }

    fn unsigned_order() -> UnsignedMakerPostOnlyOrder {
        build_unsigned_maker_post_only_order(buy_request(), market(), account(), 1_777_000_000)
            .unwrap()
    }

    fn dry_run_input() -> OrderDryRunInput {
        OrderDryRunInput {
            order: unsigned_order(),
            mode: DryRunOperationalMode::Simulation,
            flags: DryRunFeatureFlags {
                enable_live_trading: false,
                enable_real_orders: false,
            },
            risk: DryRunRiskSnapshot { approved: true },
            market: market(),
            latency: DryRunLatencySnapshot {
                observed_latency_ms: 25,
                max_latency_ms: 50,
            },
            timeout: DryRunTimeoutSnapshot {
                planned_timeout_ms: 300,
                max_timeout_ms: 500,
            },
            audit: DryRunAuditSnapshot {
                pre_execution_log_present: true,
                correlation_id_present: true,
            },
        }
    }

    fn dry_run_approval_for_signature_gate() -> OrderDryRunApproval {
        OrderDryRunApproval {
            order: unsigned_order(),
            blocks_signature: false,
            blocks_send: false,
            observed_latency_ms: 25,
            planned_timeout_ms: 300,
        }
    }

    fn signature_auth_input() -> OrderSignatureAuthInput {
        OrderSignatureAuthInput {
            dry_run: dry_run_approval_for_signature_gate(),
            signature_type: OrderSignatureType::PolyProxy,
            private_key_policy: PrivateKeyPolicy::AvailableForFutureAuthorizedSigner,
            l1_domain: L1AuthDomainSpec {
                version: 1,
                chain_id: 137,
            },
            exchange_domain: ExchangeDomainSpec {
                version: 2,
                chain_id: 137,
                verifying_contract_present: true,
            },
            payload: V2OrderSigningPayloadSpec {
                timestamp_ms_present: true,
                metadata_bytes32_present: true,
                builder_bytes32_present: true,
                removed_v1_fields_absent: true,
            },
            l2_credentials: L2CredentialPresence {
                poly_address_present: true,
                api_key_present: true,
                secret_present: true,
                passphrase_present: true,
            },
            signature_check: SignatureCheck::Valid,
            l1_nonce_check: L1NonceCheck::Fresh,
        }
    }

    fn signature_gate_for_submission() -> OrderSignatureAuthGate {
        OrderSignatureAuthGate {
            signature_type: OrderSignatureType::PolyProxy,
            exchange_domain_version: 2,
            l1_auth_domain_version: 1,
            blocks_signing: false,
            blocks_l2_auth: false,
            blocks_send: false,
        }
    }

    fn submission_retry_policy() -> OrderSubmissionRetryPolicy {
        OrderSubmissionRetryPolicy {
            max_retry_attempts: 2,
            backoff_required: true,
        }
    }

    fn submission_input() -> OrderSubmissionInput {
        OrderSubmissionInput {
            endpoint: OrderSubmissionEndpoint::ClobPostOrder,
            mode: OrderSubmissionMode::LiveTrading,
            flags: OrderSubmissionFlags {
                enable_live_trading: true,
                enable_real_orders: true,
            },
            auth_gate: signature_gate_for_submission(),
            prerequisites: OrderSubmissionPrerequisites {
                read_only_public_approved: true,
                read_only_private_approved: true,
                dry_run_approved: true,
                formal_authorization: true,
                blocker_001_resolved: true,
                auth_blocker_001_resolved: true,
            },
            retry_policy: submission_retry_policy(),
        }
    }

    fn post_send_submission_decision() -> OrderSubmissionDecision {
        OrderSubmissionDecision {
            action: OrderSubmissionRecoveryAction::RevalidateOrderState,
            retry_allowed: false,
            assumes_execution_success: false,
            requires_open_orders_check: true,
            requires_fills_check: true,
        }
    }

    fn post_send_validation_input() -> PostSendValidationInput {
        PostSendValidationInput {
            submitted_order_size_scaled: 1_000,
            submission_decision: post_send_submission_decision(),
            response_delayed: false,
            order: PostSendOrderSnapshot {
                checked: true,
                found: true,
                status: PostSendOrderStatus::Live,
                original_size_scaled: 1_000,
                size_matched_scaled: 0,
                present_in_open_orders: true,
                age_ms: 100,
            },
            trades: PostSendTradesSnapshot {
                checked: true,
                confirmed_fill_size_scaled: 0,
                pending_fill_size_scaled: 0,
                failed_fill_size_scaled: 0,
            },
            position: PostSendPositionSnapshot {
                checked: true,
                position_delta_scaled: 0,
            },
            policy: PostSendValidationPolicy {
                max_pending_age_ms: 300,
            },
        }
    }

    fn cancel_input() -> OrderCancelInput {
        OrderCancelInput {
            endpoint: OrderCancelEndpoint::ClobDeleteOrder,
            reason: OrderCancelReason::Timeout,
            mode: OrderCancelMode::LiveTrading,
            flags: OrderCancelFlags {
                enable_live_trading: true,
                enable_real_orders: true,
            },
            auth_gate: signature_gate_for_submission(),
            prerequisites: OrderCancelPrerequisites {
                read_only_private_approved: true,
                dry_run_approved: true,
                post_send_validation_completed: true,
                formal_authorization: true,
                blocker_001_resolved: true,
                auth_blocker_001_resolved: true,
            },
            target: OrderCancelTarget {
                order_id_present: true,
                original_size_scaled: 1_000,
                filled_size_scaled: 0,
                found_in_open_orders: true,
            },
            retry_policy: submission_retry_policy(),
        }
    }

    #[test]
    fn builds_unsigned_maker_post_only_buy_order_without_sending() {
        let order =
            build_unsigned_maker_post_only_order(buy_request(), market(), account(), 1_777_000_000)
                .unwrap();

        assert_eq!(order.side, OrderSide::Buy);
        assert_eq!(order.time_in_force, OrderTimeInForce::Gtc);
        assert!(order.post_only);
        assert_eq!(order.price_scaled, 5_000);
        assert_eq!(order.size_scaled, 1_000);
        assert_eq!(order.notional_scaled, 500);
        assert_eq!(order.tick_size_scaled, 100);
        assert_eq!(order.maker_fee_rate_bps, 0);
        assert_eq!(order.taker_fee_rate_bps, 8);
    }

    #[test]
    fn builds_unsigned_maker_post_only_sell_order_without_sending() {
        let request = MakerPostOnlyOrderRequest {
            side: OrderSide::Sell,
            price_scaled: 5_200,
            ..buy_request()
        };

        let order =
            build_unsigned_maker_post_only_order(request, market(), account(), 1_777_000_000)
                .unwrap();

        assert_eq!(order.side, OrderSide::Sell);
        assert_eq!(order.notional_scaled, 520);
    }

    #[test]
    fn builds_unsigned_gtd_order_with_valid_expiration() {
        let now = 1_777_000_000;
        let request = MakerPostOnlyOrderRequest {
            time_in_force: OrderTimeInForce::Gtd,
            expiration_unix_seconds: Some(now + 120),
            ..buy_request()
        };

        let order =
            build_unsigned_maker_post_only_order(request, market(), account(), now).unwrap();

        assert_eq!(order.time_in_force, OrderTimeInForce::Gtd);
        assert_eq!(order.expiration_unix_seconds, Some(now + 120));
    }

    #[test]
    fn rejects_price_that_does_not_respect_tick_size() {
        let request = MakerPostOnlyOrderRequest {
            price_scaled: 5_050,
            ..buy_request()
        };

        let error =
            build_unsigned_maker_post_only_order(request, market(), account(), 1_777_000_000)
                .unwrap_err();

        assert_eq!(error, MakerPostOnlyOrderError::PriceDoesNotRespectTickSize);
        assert!(error.blocks_order());
    }

    #[test]
    fn rejects_missing_fee_parameters() {
        let market = MarketExecutionContext {
            maker_fee_rate_bps: None,
            ..market()
        };

        let error =
            build_unsigned_maker_post_only_order(buy_request(), market, account(), 1_777_000_000)
                .unwrap_err();

        assert_eq!(error, MakerPostOnlyOrderError::MissingFeeParameters);
    }

    #[test]
    fn rejects_closed_market() {
        let market = MarketExecutionContext {
            market_open: false,
            ..market()
        };

        let error =
            build_unsigned_maker_post_only_order(buy_request(), market, account(), 1_777_000_000)
                .unwrap_err();

        assert_eq!(error, MakerPostOnlyOrderError::MarketClosed);
    }

    #[test]
    fn rejects_market_not_accepting_orders() {
        let market = MarketExecutionContext {
            accepting_orders: false,
            ..market()
        };

        let error =
            build_unsigned_maker_post_only_order(buy_request(), market, account(), 1_777_000_000)
                .unwrap_err();

        assert_eq!(error, MakerPostOnlyOrderError::MarketNotAcceptingOrders);
    }

    #[test]
    fn rejects_buy_with_insufficient_collateral() {
        let account = AccountExecutionSnapshot {
            available_collateral_scaled: 499,
            ..account()
        };

        let error =
            build_unsigned_maker_post_only_order(buy_request(), market(), account, 1_777_000_000)
                .unwrap_err();

        assert_eq!(error, MakerPostOnlyOrderError::InsufficientCollateral);
    }

    #[test]
    fn rejects_sell_with_insufficient_shares() {
        let request = MakerPostOnlyOrderRequest {
            side: OrderSide::Sell,
            price_scaled: 5_200,
            ..buy_request()
        };
        let account = AccountExecutionSnapshot {
            available_shares_scaled: 999,
            ..account()
        };

        let error = build_unsigned_maker_post_only_order(request, market(), account, 1_777_000_000)
            .unwrap_err();

        assert_eq!(error, MakerPostOnlyOrderError::InsufficientShares);
    }

    #[test]
    fn rejects_post_only_buy_that_would_cross_book() {
        let request = MakerPostOnlyOrderRequest {
            price_scaled: 5_100,
            ..buy_request()
        };

        let error =
            build_unsigned_maker_post_only_order(request, market(), account(), 1_777_000_000)
                .unwrap_err();

        assert_eq!(error, MakerPostOnlyOrderError::PostOnlyWouldCrossBook);
    }

    #[test]
    fn rejects_post_only_sell_that_would_cross_book() {
        let request = MakerPostOnlyOrderRequest {
            side: OrderSide::Sell,
            price_scaled: 4_900,
            ..buy_request()
        };

        let error =
            build_unsigned_maker_post_only_order(request, market(), account(), 1_777_000_000)
                .unwrap_err();

        assert_eq!(error, MakerPostOnlyOrderError::PostOnlyWouldCrossBook);
    }

    #[test]
    fn rejects_post_only_with_market_order_type() {
        let request = MakerPostOnlyOrderRequest {
            time_in_force: OrderTimeInForce::Fok,
            ..buy_request()
        };

        let error =
            build_unsigned_maker_post_only_order(request, market(), account(), 1_777_000_000)
                .unwrap_err();

        assert_eq!(error, MakerPostOnlyOrderError::InvalidPostOnlyOrderType);
    }

    #[test]
    fn rejects_order_below_minimum_size() {
        let request = MakerPostOnlyOrderRequest {
            size_scaled: 499,
            ..buy_request()
        };

        let error =
            build_unsigned_maker_post_only_order(request, market(), account(), 1_777_000_000)
                .unwrap_err();

        assert_eq!(error, MakerPostOnlyOrderError::OrderBelowMinimumSize);
    }

    #[test]
    fn rejects_invalid_gtd_expiration() {
        let now = 1_777_000_000;
        let request = MakerPostOnlyOrderRequest {
            time_in_force: OrderTimeInForce::Gtd,
            expiration_unix_seconds: Some(now + 60),
            ..buy_request()
        };

        let error =
            build_unsigned_maker_post_only_order(request, market(), account(), now).unwrap_err();

        assert_eq!(error, MakerPostOnlyOrderError::InvalidExpiration);
    }

    #[test]
    fn rejects_missing_token() {
        let market = MarketExecutionContext {
            token_id_present: false,
            ..market()
        };

        let error =
            build_unsigned_maker_post_only_order(buy_request(), market, account(), 1_777_000_000)
                .unwrap_err();

        assert_eq!(error, MakerPostOnlyOrderError::MissingToken);
    }

    #[test]
    fn approves_order_dry_run_without_signature_or_send() {
        let approval = execute_order_dry_run(dry_run_input()).unwrap();

        assert_eq!(approval.order, unsigned_order());
        assert!(approval.blocks_signature);
        assert!(approval.blocks_send);
        assert_eq!(approval.observed_latency_ms, 25);
        assert_eq!(approval.planned_timeout_ms, 300);
    }

    #[test]
    fn rejects_order_dry_run_when_risk_rejects() {
        let input = OrderDryRunInput {
            risk: DryRunRiskSnapshot { approved: false },
            ..dry_run_input()
        };

        let error = execute_order_dry_run(input).unwrap_err();

        assert_eq!(error, OrderDryRunError::RiskRejected);
        assert!(error.blocks_signature_and_send());
    }

    #[test]
    fn rejects_order_dry_run_when_real_orders_flag_is_enabled() {
        let input = OrderDryRunInput {
            flags: DryRunFeatureFlags {
                enable_live_trading: false,
                enable_real_orders: true,
            },
            ..dry_run_input()
        };

        let error = execute_order_dry_run(input).unwrap_err();

        assert_eq!(error, OrderDryRunError::RealOrdersFlagEnabled);
    }

    #[test]
    fn rejects_order_dry_run_when_live_trading_flag_is_enabled() {
        let input = OrderDryRunInput {
            flags: DryRunFeatureFlags {
                enable_live_trading: true,
                enable_real_orders: false,
            },
            ..dry_run_input()
        };

        let error = execute_order_dry_run(input).unwrap_err();

        assert_eq!(error, OrderDryRunError::LiveTradingBlocked);
    }

    #[test]
    fn rejects_order_dry_run_when_live_trading_mode_is_requested() {
        let input = OrderDryRunInput {
            mode: DryRunOperationalMode::LiveTrading,
            ..dry_run_input()
        };

        let error = execute_order_dry_run(input).unwrap_err();

        assert_eq!(error, OrderDryRunError::LiveTradingBlocked);
    }

    #[test]
    fn rejects_order_dry_run_when_market_is_closed() {
        let input = OrderDryRunInput {
            market: MarketExecutionContext {
                market_open: false,
                ..market()
            },
            ..dry_run_input()
        };

        let error = execute_order_dry_run(input).unwrap_err();

        assert_eq!(error, OrderDryRunError::MarketRejected);
    }

    #[test]
    fn rejects_order_dry_run_when_latency_is_high() {
        let input = OrderDryRunInput {
            latency: DryRunLatencySnapshot {
                observed_latency_ms: 51,
                max_latency_ms: 50,
            },
            ..dry_run_input()
        };

        let error = execute_order_dry_run(input).unwrap_err();

        assert_eq!(error, OrderDryRunError::LatencyRejected);
    }

    #[test]
    fn rejects_order_dry_run_when_timeout_is_invalid() {
        let input = OrderDryRunInput {
            timeout: DryRunTimeoutSnapshot {
                planned_timeout_ms: 501,
                max_timeout_ms: 500,
            },
            ..dry_run_input()
        };

        let error = execute_order_dry_run(input).unwrap_err();

        assert_eq!(error, OrderDryRunError::TimeoutRejected);
    }

    #[test]
    fn rejects_order_dry_run_when_audit_is_missing() {
        let input = OrderDryRunInput {
            audit: DryRunAuditSnapshot {
                pre_execution_log_present: false,
                correlation_id_present: true,
            },
            ..dry_run_input()
        };

        let error = execute_order_dry_run(input).unwrap_err();

        assert_eq!(error, OrderDryRunError::AuditRejected);
    }

    #[test]
    fn rejects_order_dry_run_when_payload_is_not_post_only() {
        let input = OrderDryRunInput {
            order: UnsignedMakerPostOnlyOrder {
                post_only: false,
                ..unsigned_order()
            },
            ..dry_run_input()
        };

        let error = execute_order_dry_run(input).unwrap_err();

        assert_eq!(error, OrderDryRunError::PayloadRejected);
    }

    #[test]
    fn accepts_signature_auth_contract_but_keeps_send_blocked() {
        let gate = validate_order_signature_authentication(signature_auth_input()).unwrap();

        assert_eq!(gate.signature_type, OrderSignatureType::PolyProxy);
        assert_eq!(gate.exchange_domain_version, 2);
        assert_eq!(gate.l1_auth_domain_version, 1);
        assert!(!gate.blocks_signing);
        assert!(!gate.blocks_l2_auth);
        assert!(gate.blocks_send);
    }

    #[test]
    fn rejects_signature_auth_when_dry_run_still_blocks_signature() {
        let input = OrderSignatureAuthInput {
            dry_run: OrderDryRunApproval {
                blocks_signature: true,
                ..dry_run_approval_for_signature_gate()
            },
            ..signature_auth_input()
        };

        let error = validate_order_signature_authentication(input).unwrap_err();

        assert_eq!(error, OrderSignatureAuthError::DryRunStillBlocksSignature);
        assert!(error.blocks_send());
    }

    #[test]
    fn rejects_signature_auth_when_private_key_policy_is_prohibited() {
        let input = OrderSignatureAuthInput {
            private_key_policy: PrivateKeyPolicy::Prohibited,
            ..signature_auth_input()
        };

        let error = validate_order_signature_authentication(input).unwrap_err();

        assert_eq!(error, OrderSignatureAuthError::PrivateKeyProhibited);
    }

    #[test]
    fn rejects_signature_auth_when_l2_credentials_are_missing() {
        let input = OrderSignatureAuthInput {
            l2_credentials: L2CredentialPresence {
                api_key_present: false,
                ..signature_auth_input().l2_credentials
            },
            ..signature_auth_input()
        };

        let error = validate_order_signature_authentication(input).unwrap_err();

        assert_eq!(error, OrderSignatureAuthError::MissingL2Credentials);
    }

    #[test]
    fn rejects_signature_auth_when_l1_domain_is_invalid() {
        let input = OrderSignatureAuthInput {
            l1_domain: L1AuthDomainSpec {
                version: 2,
                chain_id: 137,
            },
            ..signature_auth_input()
        };

        let error = validate_order_signature_authentication(input).unwrap_err();

        assert_eq!(error, OrderSignatureAuthError::InvalidL1AuthDomain);
    }

    #[test]
    fn rejects_signature_auth_when_exchange_domain_is_invalid() {
        let input = OrderSignatureAuthInput {
            exchange_domain: ExchangeDomainSpec {
                version: 1,
                chain_id: 137,
                verifying_contract_present: true,
            },
            ..signature_auth_input()
        };

        let error = validate_order_signature_authentication(input).unwrap_err();

        assert_eq!(error, OrderSignatureAuthError::InvalidExchangeDomain);
    }

    #[test]
    fn rejects_signature_auth_when_v2_payload_is_invalid() {
        let input = OrderSignatureAuthInput {
            payload: V2OrderSigningPayloadSpec {
                removed_v1_fields_absent: false,
                ..signature_auth_input().payload
            },
            ..signature_auth_input()
        };

        let error = validate_order_signature_authentication(input).unwrap_err();

        assert_eq!(error, OrderSignatureAuthError::InvalidV2OrderPayload);
    }

    #[test]
    fn rejects_signature_auth_when_private_key_signature_was_not_generated() {
        let input = OrderSignatureAuthInput {
            signature_check: SignatureCheck::NotGenerated,
            ..signature_auth_input()
        };

        let error = validate_order_signature_authentication(input).unwrap_err();

        assert_eq!(error, OrderSignatureAuthError::MissingPrivateKey);
    }

    #[test]
    fn rejects_signature_auth_when_signature_is_invalid() {
        let input = OrderSignatureAuthInput {
            signature_check: SignatureCheck::Invalid,
            ..signature_auth_input()
        };

        let error = validate_order_signature_authentication(input).unwrap_err();

        assert_eq!(error, OrderSignatureAuthError::InvalidSignature);
    }

    #[test]
    fn rejects_signature_auth_when_l1_nonce_is_missing() {
        let input = OrderSignatureAuthInput {
            l1_nonce_check: L1NonceCheck::Missing,
            ..signature_auth_input()
        };

        let error = validate_order_signature_authentication(input).unwrap_err();

        assert_eq!(error, OrderSignatureAuthError::NonceMissing);
    }

    #[test]
    fn rejects_signature_auth_when_l1_nonce_is_reused() {
        let input = OrderSignatureAuthInput {
            l1_nonce_check: L1NonceCheck::Reused,
            ..signature_auth_input()
        };

        let error = validate_order_signature_authentication(input).unwrap_err();

        assert_eq!(error, OrderSignatureAuthError::NonceAlreadyUsed);
    }

    #[test]
    fn defines_future_clob_post_order_submission_plan_when_all_gates_pass() {
        let plan = define_order_submission_plan(submission_input()).unwrap();

        assert_eq!(plan.endpoint, OrderSubmissionEndpoint::ClobPostOrder);
        assert!(plan.network_call_allowed);
        assert!(plan.requires_post_send_revalidation);
        assert_eq!(plan.max_retry_attempts, 2);
    }

    #[test]
    fn rejects_relayer_gasless_as_clob_order_submission_endpoint() {
        let input = OrderSubmissionInput {
            endpoint: OrderSubmissionEndpoint::RelayerGasless,
            ..submission_input()
        };

        let error = define_order_submission_plan(input).unwrap_err();

        assert_eq!(error, OrderSubmissionGateError::WrongEndpointForClobOrder);
        assert!(error.blocks_send());
    }

    #[test]
    fn rejects_submission_when_live_trading_flag_is_disabled() {
        let input = OrderSubmissionInput {
            flags: OrderSubmissionFlags {
                enable_live_trading: false,
                enable_real_orders: true,
            },
            ..submission_input()
        };

        let error = define_order_submission_plan(input).unwrap_err();

        assert_eq!(error, OrderSubmissionGateError::LiveTradingFlagDisabled);
    }

    #[test]
    fn rejects_submission_when_mode_is_not_live_trading() {
        let input = OrderSubmissionInput {
            mode: OrderSubmissionMode::PaperTrading,
            ..submission_input()
        };

        let error = define_order_submission_plan(input).unwrap_err();

        assert_eq!(error, OrderSubmissionGateError::LiveTradingModeRequired);
    }

    #[test]
    fn rejects_submission_when_private_read_only_is_not_approved() {
        let input = OrderSubmissionInput {
            prerequisites: OrderSubmissionPrerequisites {
                read_only_private_approved: false,
                ..submission_input().prerequisites
            },
            ..submission_input()
        };

        let error = define_order_submission_plan(input).unwrap_err();

        assert_eq!(error, OrderSubmissionGateError::ReadOnlyNotApproved);
    }

    #[test]
    fn rejects_submission_when_dry_run_is_not_approved() {
        let input = OrderSubmissionInput {
            prerequisites: OrderSubmissionPrerequisites {
                dry_run_approved: false,
                ..submission_input().prerequisites
            },
            ..submission_input()
        };

        let error = define_order_submission_plan(input).unwrap_err();

        assert_eq!(error, OrderSubmissionGateError::DryRunNotApproved);
    }

    #[test]
    fn rejects_submission_when_signature_auth_still_blocks_send() {
        let input = OrderSubmissionInput {
            auth_gate: OrderSignatureAuthGate {
                blocks_send: true,
                ..signature_gate_for_submission()
            },
            ..submission_input()
        };

        let error = define_order_submission_plan(input).unwrap_err();

        assert_eq!(
            error,
            OrderSubmissionGateError::SignatureAuthStillBlocksSend
        );
    }

    #[test]
    fn rejects_submission_while_blocker_001_is_active() {
        let input = OrderSubmissionInput {
            prerequisites: OrderSubmissionPrerequisites {
                blocker_001_resolved: false,
                ..submission_input().prerequisites
            },
            ..submission_input()
        };

        let error = define_order_submission_plan(input).unwrap_err();

        assert_eq!(error, OrderSubmissionGateError::HeartbeatBlockerActive);
    }

    #[test]
    fn rejects_submission_while_auth_blocker_001_is_active() {
        let input = OrderSubmissionInput {
            prerequisites: OrderSubmissionPrerequisites {
                auth_blocker_001_resolved: false,
                ..submission_input().prerequisites
            },
            ..submission_input()
        };

        let error = define_order_submission_plan(input).unwrap_err();

        assert_eq!(
            error,
            OrderSubmissionGateError::PrivateClobAuthBlockerActive
        );
    }

    #[test]
    fn classifies_successful_submission_as_revalidation_required() {
        let decision = classify_order_submission_observation(
            OrderSubmissionObservation::SuccessLive,
            submission_retry_policy(),
        )
        .unwrap();

        assert_eq!(
            decision.action,
            OrderSubmissionRecoveryAction::RevalidateOrderState
        );
        assert!(!decision.retry_allowed);
        assert!(!decision.assumes_execution_success);
        assert!(decision.requires_open_orders_check);
        assert!(decision.requires_fills_check);
    }

    #[test]
    fn classifies_rejected_submission_as_abort_and_log() {
        let decision = classify_order_submission_observation(
            OrderSubmissionObservation::Rejected,
            submission_retry_policy(),
        )
        .unwrap();

        assert_eq!(decision.action, OrderSubmissionRecoveryAction::AbortAndLog);
        assert!(!decision.retry_allowed);
        assert!(!decision.requires_open_orders_check);
    }

    #[test]
    fn classifies_timeout_as_abort_and_revalidate() {
        let decision = classify_order_submission_observation(
            OrderSubmissionObservation::Timeout,
            submission_retry_policy(),
        )
        .unwrap();

        assert_eq!(
            decision.action,
            OrderSubmissionRecoveryAction::AbortAndRevalidate
        );
        assert!(!decision.retry_allowed);
        assert!(decision.requires_open_orders_check);
        assert!(decision.requires_fills_check);
    }

    #[test]
    fn classifies_429_as_limited_retry_with_backoff() {
        let decision = classify_order_submission_observation(
            OrderSubmissionObservation::RateLimited429,
            submission_retry_policy(),
        )
        .unwrap();

        assert_eq!(
            decision.action,
            OrderSubmissionRecoveryAction::BackoffAndRetryLimited
        );
        assert!(decision.retry_allowed);
        assert!(!decision.assumes_execution_success);
    }

    #[test]
    fn classifies_5xx_as_limited_retry_with_backoff() {
        let decision = classify_order_submission_observation(
            OrderSubmissionObservation::Server5xx,
            submission_retry_policy(),
        )
        .unwrap();

        assert_eq!(
            decision.action,
            OrderSubmissionRecoveryAction::BackoffAndRetryLimited
        );
        assert!(decision.retry_allowed);
    }

    #[test]
    fn classifies_ambiguous_response_as_revalidation_before_next_action() {
        let decision = classify_order_submission_observation(
            OrderSubmissionObservation::Ambiguous,
            submission_retry_policy(),
        )
        .unwrap();

        assert_eq!(
            decision.action,
            OrderSubmissionRecoveryAction::RevalidateBeforeAnyNextAction
        );
        assert!(!decision.retry_allowed);
        assert!(decision.requires_open_orders_check);
        assert!(decision.requires_fills_check);
    }

    #[test]
    fn rejects_submission_classification_without_backoff_policy() {
        let error = classify_order_submission_observation(
            OrderSubmissionObservation::RateLimited429,
            OrderSubmissionRetryPolicy {
                max_retry_attempts: 2,
                backoff_required: false,
            },
        )
        .unwrap_err();

        assert_eq!(error, OrderSubmissionGateError::InvalidRetryPolicy);
    }

    #[test]
    fn validates_post_send_order_without_fill_as_monitoring_only() {
        let result = validate_post_send_order_state(post_send_validation_input()).unwrap();

        assert_eq!(
            result.action,
            PostSendValidationAction::NoFillKeepMonitoring
        );
        assert_eq!(result.filled_size_scaled, 0);
        assert_eq!(result.remaining_size_scaled, 1_000);
        assert!(!result.cancel_plan_required);
        assert!(!result.position_reconciliation_required);
        assert!(!result.assumes_execution_success);
    }

    #[test]
    fn validates_post_send_partial_fill_as_cancel_and_reconcile() {
        let input = PostSendValidationInput {
            order: PostSendOrderSnapshot {
                size_matched_scaled: 400,
                ..post_send_validation_input().order
            },
            trades: PostSendTradesSnapshot {
                confirmed_fill_size_scaled: 400,
                ..post_send_validation_input().trades
            },
            position: PostSendPositionSnapshot {
                position_delta_scaled: 400,
                ..post_send_validation_input().position
            },
            ..post_send_validation_input()
        };

        let result = validate_post_send_order_state(input).unwrap();

        assert_eq!(
            result.action,
            PostSendValidationAction::PartialFillCancelRemainderAndReconcile
        );
        assert_eq!(result.filled_size_scaled, 400);
        assert_eq!(result.remaining_size_scaled, 600);
        assert!(result.cancel_plan_required);
        assert!(result.position_reconciliation_required);
        assert!(!result.assumes_execution_success);
    }

    #[test]
    fn validates_post_send_full_fill_as_position_reconciliation() {
        let input = PostSendValidationInput {
            order: PostSendOrderSnapshot {
                status: PostSendOrderStatus::Matched,
                size_matched_scaled: 1_000,
                present_in_open_orders: false,
                ..post_send_validation_input().order
            },
            trades: PostSendTradesSnapshot {
                confirmed_fill_size_scaled: 1_000,
                ..post_send_validation_input().trades
            },
            position: PostSendPositionSnapshot {
                position_delta_scaled: 1_000,
                ..post_send_validation_input().position
            },
            ..post_send_validation_input()
        };

        let result = validate_post_send_order_state(input).unwrap();

        assert_eq!(
            result.action,
            PostSendValidationAction::FullFillReconcilePosition
        );
        assert_eq!(result.filled_size_scaled, 1_000);
        assert_eq!(result.remaining_size_scaled, 0);
        assert!(!result.cancel_plan_required);
        assert!(result.position_reconciliation_required);
        assert!(!result.assumes_execution_success);
    }

    #[test]
    fn validates_hanging_open_order_as_cancel_plan_required() {
        let input = PostSendValidationInput {
            order: PostSendOrderSnapshot {
                age_ms: 301,
                ..post_send_validation_input().order
            },
            ..post_send_validation_input()
        };

        let result = validate_post_send_order_state(input).unwrap();

        assert_eq!(
            result.action,
            PostSendValidationAction::HangingOrderRequiresCancelPlan
        );
        assert_eq!(result.remaining_size_scaled, 1_000);
        assert!(result.cancel_plan_required);
        assert!(result.position_reconciliation_required);
        assert!(!result.assumes_execution_success);
    }

    #[test]
    fn validates_delayed_response_as_revalidate_later() {
        let input = PostSendValidationInput {
            response_delayed: true,
            trades: PostSendTradesSnapshot {
                pending_fill_size_scaled: 250,
                ..post_send_validation_input().trades
            },
            ..post_send_validation_input()
        };

        let result = validate_post_send_order_state(input).unwrap();

        assert_eq!(
            result.action,
            PostSendValidationAction::DelayedResponseRevalidateLater
        );
        assert_eq!(result.remaining_size_scaled, 1_000);
        assert!(!result.cancel_plan_required);
        assert!(result.position_reconciliation_required);
        assert!(!result.assumes_execution_success);
    }

    #[test]
    fn validates_missing_order_after_send_as_divergence_lock() {
        let input = PostSendValidationInput {
            order: PostSendOrderSnapshot {
                found: false,
                present_in_open_orders: false,
                ..post_send_validation_input().order
            },
            ..post_send_validation_input()
        };

        let result = validate_post_send_order_state(input).unwrap();

        assert_eq!(
            result.action,
            PostSendValidationAction::DivergenceRequiresLock
        );
        assert!(result.position_reconciliation_required);
        assert!(!result.assumes_execution_success);
    }

    #[test]
    fn rejects_post_send_validation_when_trades_check_is_missing() {
        let input = PostSendValidationInput {
            trades: PostSendTradesSnapshot {
                checked: false,
                ..post_send_validation_input().trades
            },
            ..post_send_validation_input()
        };

        let error = validate_post_send_order_state(input).unwrap_err();

        assert_eq!(error, PostSendValidationError::MissingTradesCheck);
        assert!(error.blocks_next_action());
    }

    #[test]
    fn rejects_post_send_validation_when_fill_exceeds_order_size() {
        let input = PostSendValidationInput {
            order: PostSendOrderSnapshot {
                size_matched_scaled: 1_001,
                ..post_send_validation_input().order
            },
            trades: PostSendTradesSnapshot {
                confirmed_fill_size_scaled: 1_001,
                ..post_send_validation_input().trades
            },
            ..post_send_validation_input()
        };

        let error = validate_post_send_order_state(input).unwrap_err();

        assert_eq!(error, PostSendValidationError::InconsistentFillState);
    }

    #[test]
    fn rejects_post_send_validation_when_position_exceeds_confirmed_fill() {
        let input = PostSendValidationInput {
            position: PostSendPositionSnapshot {
                position_delta_scaled: 1,
                ..post_send_validation_input().position
            },
            ..post_send_validation_input()
        };

        let error = validate_post_send_order_state(input).unwrap_err();

        assert_eq!(error, PostSendValidationError::InconsistentFillState);
    }

    #[test]
    fn defines_future_cancel_plan_for_existing_open_order() {
        let plan = define_order_cancel_plan(cancel_input()).unwrap();

        assert_eq!(plan.endpoint, OrderCancelEndpoint::ClobDeleteOrder);
        assert_eq!(plan.reason, OrderCancelReason::Timeout);
        assert!(plan.best_effort);
        assert!(plan.network_call_allowed);
        assert!(plan.requires_open_orders_revalidation);
        assert!(plan.requires_fills_reconciliation);
        assert_eq!(plan.cancel_remaining_size_scaled, 1_000);
        assert_eq!(plan.max_retry_attempts, 2);
    }

    #[test]
    fn defines_cancel_plan_for_kill_switch_reason() {
        let input = OrderCancelInput {
            reason: OrderCancelReason::KillSwitch,
            ..cancel_input()
        };

        let plan = define_order_cancel_plan(input).unwrap();

        assert_eq!(plan.reason, OrderCancelReason::KillSwitch);
        assert!(plan.best_effort);
    }

    #[test]
    fn defines_cancel_plan_for_cycle_end_reason() {
        let input = OrderCancelInput {
            reason: OrderCancelReason::CycleEnd,
            ..cancel_input()
        };

        let plan = define_order_cancel_plan(input).unwrap();

        assert_eq!(plan.reason, OrderCancelReason::CycleEnd);
        assert!(plan.requires_open_orders_revalidation);
    }

    #[test]
    fn rejects_cancel_when_order_is_already_filled() {
        let input = OrderCancelInput {
            target: OrderCancelTarget {
                filled_size_scaled: 1_000,
                ..cancel_input().target
            },
            ..cancel_input()
        };

        let error = define_order_cancel_plan(input).unwrap_err();

        assert_eq!(error, OrderCancelGateError::OrderAlreadyFullyFilled);
        assert!(error.blocks_cancel());
    }

    #[test]
    fn rejects_cancel_when_order_is_not_found_in_open_orders() {
        let input = OrderCancelInput {
            target: OrderCancelTarget {
                found_in_open_orders: false,
                ..cancel_input().target
            },
            ..cancel_input()
        };

        let error = define_order_cancel_plan(input).unwrap_err();

        assert_eq!(error, OrderCancelGateError::OrderNotOpen);
    }

    #[test]
    fn defines_partial_fill_cancel_remaining_size() {
        let input = OrderCancelInput {
            target: OrderCancelTarget {
                filled_size_scaled: 400,
                ..cancel_input().target
            },
            ..cancel_input()
        };

        let plan = define_order_cancel_plan(input).unwrap();

        assert_eq!(plan.cancel_remaining_size_scaled, 600);
        assert!(plan.requires_fills_reconciliation);
    }

    #[test]
    fn rejects_cancel_while_blocker_001_is_active() {
        let input = OrderCancelInput {
            prerequisites: OrderCancelPrerequisites {
                blocker_001_resolved: false,
                ..cancel_input().prerequisites
            },
            ..cancel_input()
        };

        let error = define_order_cancel_plan(input).unwrap_err();

        assert_eq!(error, OrderCancelGateError::HeartbeatBlockerActive);
    }

    #[test]
    fn rejects_cancel_while_auth_blocker_001_is_active() {
        let input = OrderCancelInput {
            prerequisites: OrderCancelPrerequisites {
                auth_blocker_001_resolved: false,
                ..cancel_input().prerequisites
            },
            ..cancel_input()
        };

        let error = define_order_cancel_plan(input).unwrap_err();

        assert_eq!(error, OrderCancelGateError::PrivateClobAuthBlockerActive);
    }

    #[test]
    fn rejects_cancel_when_signature_auth_still_blocks() {
        let input = OrderCancelInput {
            auth_gate: OrderSignatureAuthGate {
                blocks_l2_auth: true,
                ..signature_gate_for_submission()
            },
            ..cancel_input()
        };

        let error = define_order_cancel_plan(input).unwrap_err();

        assert_eq!(error, OrderCancelGateError::SignatureAuthStillBlocksCancel);
    }

    #[test]
    fn classifies_canceled_cancel_observation_as_revalidation_required() {
        let decision = classify_order_cancel_observation(
            OrderCancelObservation::Canceled,
            submission_retry_policy(),
        )
        .unwrap();

        assert_eq!(
            decision.action,
            OrderCancelRecoveryAction::RevalidateOpenOrders
        );
        assert!(!decision.retry_allowed);
        assert!(!decision.assumes_cancel_success);
        assert!(decision.requires_open_orders_check);
        assert!(decision.requires_fills_check);
    }

    #[test]
    fn classifies_api_error_cancel_observation_as_limited_retry() {
        let decision = classify_order_cancel_observation(
            OrderCancelObservation::ApiError,
            submission_retry_policy(),
        )
        .unwrap();

        assert_eq!(
            decision.action,
            OrderCancelRecoveryAction::RetryLimitedWithBackoff
        );
        assert!(decision.retry_allowed);
        assert!(!decision.assumes_cancel_success);
    }

    #[test]
    fn classifies_already_filled_cancel_observation_as_reconciliation() {
        let decision = classify_order_cancel_observation(
            OrderCancelObservation::AlreadyFilled,
            submission_retry_policy(),
        )
        .unwrap();

        assert_eq!(
            decision.action,
            OrderCancelRecoveryAction::ReconcileAsAlreadyFilled
        );
        assert!(!decision.retry_allowed);
        assert!(decision.requires_fills_check);
    }

    #[test]
    fn classifies_not_found_cancel_observation_as_revalidation_before_next_action() {
        let decision = classify_order_cancel_observation(
            OrderCancelObservation::NotFound,
            submission_retry_policy(),
        )
        .unwrap();

        assert_eq!(
            decision.action,
            OrderCancelRecoveryAction::RevalidateBeforeAnyNextAction
        );
        assert!(!decision.retry_allowed);
        assert!(decision.requires_open_orders_check);
    }
}
