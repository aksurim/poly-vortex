//! Local decision engine crate.
//!
//! Boundary: produce local decision signals.
//! This crate must not execute orders, access credentials, or mutate operational state directly.

use core::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BestBidAskSample {
    pub event_time_unix_ms: u64,
    pub received_at_unix_ms: u64,
    pub sequence: u64,
    pub bid_price_scaled: u64,
    pub bid_size_scaled: u64,
    pub ask_price_scaled: u64,
    pub ask_size_scaled: u64,
}

impl BestBidAskSample {
    pub fn validate(self, policy: OrderFlowImbalancePolicy) -> Result<(), OrderFlowImbalanceError> {
        policy.validate()?;

        if self.event_time_unix_ms == 0 || self.received_at_unix_ms == 0 {
            return Err(OrderFlowImbalanceError::MissingTimestamp);
        }

        if self.event_time_unix_ms > self.received_at_unix_ms {
            return Err(OrderFlowImbalanceError::InconsistentTimestamp);
        }

        if self.received_at_unix_ms - self.event_time_unix_ms > policy.max_delay_ms {
            return Err(OrderFlowImbalanceError::DelayedData);
        }

        if self.bid_price_scaled == 0
            || self.bid_size_scaled == 0
            || self.ask_price_scaled == 0
            || self.ask_size_scaled == 0
        {
            return Err(OrderFlowImbalanceError::MissingBookLevel);
        }

        if self.bid_price_scaled >= self.ask_price_scaled {
            return Err(OrderFlowImbalanceError::CrossedBook);
        }

        if self.bid_size_scaled > policy.max_book_size_scaled
            || self.ask_size_scaled > policy.max_book_size_scaled
        {
            return Err(OrderFlowImbalanceError::OutlierBookSize);
        }

        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OrderFlowImbalancePolicy {
    pub max_delay_ms: u64,
    pub max_book_size_scaled: u64,
}

impl OrderFlowImbalancePolicy {
    pub const DEFAULT_SAFE: Self = Self {
        max_delay_ms: 250,
        max_book_size_scaled: 1_000_000_000_000,
    };

    pub const fn validate(self) -> Result<(), OrderFlowImbalanceError> {
        if self.max_delay_ms == 0 || self.max_book_size_scaled == 0 {
            return Err(OrderFlowImbalanceError::InvalidPolicy);
        }

        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OrderFlowImbalance {
    pub value_scaled: i128,
    pub samples_used: usize,
    pub first_sequence: u64,
    pub last_sequence: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrderFlowImbalanceError {
    EmptyWindow,
    InsufficientWindow,
    MissingTimestamp,
    InconsistentTimestamp,
    DelayedData,
    MissingBookLevel,
    CrossedBook,
    OutlierBookSize,
    DuplicateOrOutOfOrderData,
    EventTimeOutOfOrder,
    InvalidPolicy,
}

impl OrderFlowImbalanceError {
    pub const fn blocks_signal(self) -> bool {
        true
    }
}

impl fmt::Display for OrderFlowImbalanceError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyWindow => formatter.write_str("order flow imbalance window is empty"),
            Self::InsufficientWindow => {
                formatter.write_str("order flow imbalance requires at least two samples")
            }
            Self::MissingTimestamp => {
                formatter.write_str("order flow imbalance sample timestamp is missing")
            }
            Self::InconsistentTimestamp => {
                formatter.write_str("order flow imbalance sample timestamp is inconsistent")
            }
            Self::DelayedData => formatter.write_str("order flow imbalance sample is delayed"),
            Self::MissingBookLevel => {
                formatter.write_str("order flow imbalance sample book level is missing")
            }
            Self::CrossedBook => formatter.write_str("order flow imbalance sample book is crossed"),
            Self::OutlierBookSize => {
                formatter.write_str("order flow imbalance sample book size is an outlier")
            }
            Self::DuplicateOrOutOfOrderData => {
                formatter.write_str("order flow imbalance sample sequence is duplicated or old")
            }
            Self::EventTimeOutOfOrder => {
                formatter.write_str("order flow imbalance sample event time is out of order")
            }
            Self::InvalidPolicy => formatter.write_str("order flow imbalance policy is invalid"),
        }
    }
}

impl core::error::Error for OrderFlowImbalanceError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TradeSide {
    Buy,
    Sell,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TradeSample {
    pub event_time_unix_ms: u64,
    pub received_at_unix_ms: u64,
    pub sequence: u64,
    pub volume_scaled: u64,
    pub side: TradeSide,
}

impl TradeSample {
    pub fn validate(
        self,
        policy: CumulativeVolumeDeltaPolicy,
    ) -> Result<(), CumulativeVolumeDeltaError> {
        policy.validate()?;

        if self.event_time_unix_ms == 0 || self.received_at_unix_ms == 0 {
            return Err(CumulativeVolumeDeltaError::MissingTimestamp);
        }

        if self.event_time_unix_ms > self.received_at_unix_ms {
            return Err(CumulativeVolumeDeltaError::InconsistentTimestamp);
        }

        if self.received_at_unix_ms - self.event_time_unix_ms > policy.max_delay_ms {
            return Err(CumulativeVolumeDeltaError::DelayedData);
        }

        if self.volume_scaled == 0 {
            return Err(CumulativeVolumeDeltaError::ZeroVolume);
        }

        if self.volume_scaled > policy.max_trade_volume_scaled {
            return Err(CumulativeVolumeDeltaError::OutlierVolume);
        }

        if self.side == TradeSide::Unknown {
            return Err(CumulativeVolumeDeltaError::UnknownSide);
        }

        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CumulativeVolumeDeltaPolicy {
    pub max_delay_ms: u64,
    pub max_trade_volume_scaled: u64,
}

impl CumulativeVolumeDeltaPolicy {
    pub const DEFAULT_SAFE: Self = Self {
        max_delay_ms: 250,
        max_trade_volume_scaled: 1_000_000_000_000,
    };

    pub const fn validate(self) -> Result<(), CumulativeVolumeDeltaError> {
        if self.max_delay_ms == 0 || self.max_trade_volume_scaled == 0 {
            return Err(CumulativeVolumeDeltaError::InvalidPolicy);
        }

        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CumulativeVolumeDelta {
    pub value_scaled: i128,
    pub buy_volume_scaled: u128,
    pub sell_volume_scaled: u128,
    pub trades_used: usize,
    pub first_sequence: u64,
    pub last_sequence: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CumulativeVolumeDeltaError {
    EmptyWindow,
    MissingTimestamp,
    InconsistentTimestamp,
    DelayedData,
    ZeroVolume,
    OutlierVolume,
    UnknownSide,
    DuplicateOrOutOfOrderData,
    EventTimeOutOfOrder,
    InvalidPolicy,
}

impl CumulativeVolumeDeltaError {
    pub const fn blocks_signal(self) -> bool {
        true
    }
}

impl fmt::Display for CumulativeVolumeDeltaError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyWindow => formatter.write_str("cumulative volume delta window is empty"),
            Self::MissingTimestamp => {
                formatter.write_str("cumulative volume delta trade timestamp is missing")
            }
            Self::InconsistentTimestamp => {
                formatter.write_str("cumulative volume delta trade timestamp is inconsistent")
            }
            Self::DelayedData => formatter.write_str("cumulative volume delta trade is delayed"),
            Self::ZeroVolume => formatter.write_str("cumulative volume delta trade volume is zero"),
            Self::OutlierVolume => {
                formatter.write_str("cumulative volume delta trade volume is an outlier")
            }
            Self::UnknownSide => {
                formatter.write_str("cumulative volume delta trade side is unknown")
            }
            Self::DuplicateOrOutOfOrderData => {
                formatter.write_str("cumulative volume delta trade sequence is duplicated or old")
            }
            Self::EventTimeOutOfOrder => {
                formatter.write_str("cumulative volume delta trade event time is out of order")
            }
            Self::InvalidPolicy => formatter.write_str("cumulative volume delta policy is invalid"),
        }
    }
}

impl core::error::Error for CumulativeVolumeDeltaError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrossMarketSource {
    Binance,
    Polymarket,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CrossMarketDeltaInput {
    pub binance_event_time_unix_ms: u64,
    pub binance_received_at_unix_ms: u64,
    pub binance_price_scaled: u64,
    pub polymarket_event_time_unix_ms: u64,
    pub polymarket_received_at_unix_ms: u64,
    pub polymarket_price_scaled: u64,
    pub polymarket_bid_price_scaled: u64,
    pub polymarket_ask_price_scaled: u64,
    pub polymarket_bid_size_scaled: u64,
    pub polymarket_ask_size_scaled: u64,
}

impl CrossMarketDeltaInput {
    pub fn validate(self, policy: CrossMarketDeltaPolicy) -> Result<(), CrossMarketDeltaError> {
        policy.validate()?;

        if self.binance_event_time_unix_ms == 0
            || self.binance_received_at_unix_ms == 0
            || self.polymarket_event_time_unix_ms == 0
            || self.polymarket_received_at_unix_ms == 0
        {
            return Err(CrossMarketDeltaError::MissingTimestamp);
        }

        if self.binance_event_time_unix_ms > self.binance_received_at_unix_ms
            || self.polymarket_event_time_unix_ms > self.polymarket_received_at_unix_ms
        {
            return Err(CrossMarketDeltaError::InconsistentTimestamp);
        }

        if self.binance_received_at_unix_ms - self.binance_event_time_unix_ms > policy.max_delay_ms
        {
            return Err(CrossMarketDeltaError::DelayedSource {
                source: CrossMarketSource::Binance,
            });
        }

        if self.polymarket_received_at_unix_ms - self.polymarket_event_time_unix_ms
            > policy.max_delay_ms
        {
            return Err(CrossMarketDeltaError::DelayedSource {
                source: CrossMarketSource::Polymarket,
            });
        }

        if timestamp_skew_ms(
            self.binance_event_time_unix_ms,
            self.polymarket_event_time_unix_ms,
        ) > policy.max_timestamp_skew_ms
        {
            return Err(CrossMarketDeltaError::TimestampSkewExceeded);
        }

        if self.binance_price_scaled == 0
            || self.polymarket_price_scaled == 0
            || self.polymarket_bid_price_scaled == 0
            || self.polymarket_ask_price_scaled == 0
        {
            return Err(CrossMarketDeltaError::MissingPrice);
        }

        if self.polymarket_bid_price_scaled >= self.polymarket_ask_price_scaled {
            return Err(CrossMarketDeltaError::CrossedPolymarketBook);
        }

        if self.polymarket_ask_price_scaled - self.polymarket_bid_price_scaled
            > policy.max_polymarket_spread_scaled
        {
            return Err(CrossMarketDeltaError::AbnormalPolymarketSpread);
        }

        if self.polymarket_bid_size_scaled < policy.min_polymarket_liquidity_scaled
            || self.polymarket_ask_size_scaled < policy.min_polymarket_liquidity_scaled
        {
            return Err(CrossMarketDeltaError::InsufficientPolymarketLiquidity);
        }

        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CrossMarketDeltaPolicy {
    pub max_delay_ms: u64,
    pub max_timestamp_skew_ms: u64,
    pub max_polymarket_spread_scaled: u64,
    pub min_polymarket_liquidity_scaled: u64,
}

impl CrossMarketDeltaPolicy {
    pub const DEFAULT_SAFE: Self = Self {
        max_delay_ms: 250,
        max_timestamp_skew_ms: 500,
        max_polymarket_spread_scaled: 20_000,
        min_polymarket_liquidity_scaled: 1_000_000,
    };

    pub const fn validate(self) -> Result<(), CrossMarketDeltaError> {
        if self.max_delay_ms == 0
            || self.max_timestamp_skew_ms == 0
            || self.max_polymarket_spread_scaled == 0
            || self.min_polymarket_liquidity_scaled == 0
        {
            return Err(CrossMarketDeltaError::InvalidPolicy);
        }

        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CrossMarketDelta {
    pub value_scaled: i128,
    pub absolute_value_scaled: u128,
    pub binance_price_scaled: u64,
    pub polymarket_price_scaled: u64,
    pub timestamp_skew_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrossMarketDeltaError {
    MissingTimestamp,
    InconsistentTimestamp,
    DelayedSource { source: CrossMarketSource },
    TimestampSkewExceeded,
    MissingPrice,
    CrossedPolymarketBook,
    AbnormalPolymarketSpread,
    InsufficientPolymarketLiquidity,
    InvalidPolicy,
}

impl CrossMarketDeltaError {
    pub const fn blocks_signal(self) -> bool {
        true
    }
}

impl fmt::Display for CrossMarketDeltaError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingTimestamp => {
                formatter.write_str("cross-market delta timestamp is missing")
            }
            Self::InconsistentTimestamp => {
                formatter.write_str("cross-market delta timestamp is inconsistent")
            }
            Self::DelayedSource { source } => {
                write!(formatter, "cross-market delta source {source:?} is delayed")
            }
            Self::TimestampSkewExceeded => {
                formatter.write_str("cross-market delta timestamp skew exceeded")
            }
            Self::MissingPrice => formatter.write_str("cross-market delta price is missing"),
            Self::CrossedPolymarketBook => {
                formatter.write_str("cross-market delta Polymarket book is crossed")
            }
            Self::AbnormalPolymarketSpread => {
                formatter.write_str("cross-market delta Polymarket spread is abnormal")
            }
            Self::InsufficientPolymarketLiquidity => {
                formatter.write_str("cross-market delta Polymarket liquidity is insufficient")
            }
            Self::InvalidPolicy => formatter.write_str("cross-market delta policy is invalid"),
        }
    }
}

impl core::error::Error for CrossMarketDeltaError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VolatilitySample {
    pub event_time_unix_ms: u64,
    pub sequence: u64,
    pub value_scaled: i128,
}

impl VolatilitySample {
    pub fn validate(self, policy: VolatilityPolicy) -> Result<(), VolatilityError> {
        policy.validate()?;

        if self.event_time_unix_ms == 0 {
            return Err(VolatilityError::MissingTimestamp);
        }

        if self.value_scaled.unsigned_abs() > policy.max_abs_value_scaled {
            return Err(VolatilityError::OutlierValue);
        }

        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VolatilityPolicy {
    pub min_samples: usize,
    pub max_abs_value_scaled: u128,
    pub max_std_dev_scaled: u128,
}

impl VolatilityPolicy {
    pub const DEFAULT_SAFE: Self = Self {
        min_samples: 3,
        max_abs_value_scaled: 1_000_000_000_000,
        max_std_dev_scaled: 250_000_000_000,
    };

    pub const fn validate(self) -> Result<(), VolatilityError> {
        if self.min_samples < 2 || self.max_abs_value_scaled == 0 || self.max_std_dev_scaled == 0 {
            return Err(VolatilityError::InvalidPolicy);
        }

        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Volatility {
    pub mean_scaled: i128,
    pub variance_scaled: u128,
    pub std_dev_scaled: u128,
    pub samples_used: usize,
    pub first_sequence: u64,
    pub last_sequence: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VolatilityError {
    EmptyWindow,
    InsufficientSamples,
    MissingTimestamp,
    OutlierValue,
    DuplicateOrOutOfOrderData,
    EventTimeOutOfOrder,
    ExtremeVolatility,
    InvalidPolicy,
}

impl VolatilityError {
    pub const fn blocks_signal(self) -> bool {
        true
    }
}

impl fmt::Display for VolatilityError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyWindow => formatter.write_str("volatility window is empty"),
            Self::InsufficientSamples => {
                formatter.write_str("volatility window has insufficient samples")
            }
            Self::MissingTimestamp => formatter.write_str("volatility sample timestamp is missing"),
            Self::OutlierValue => formatter.write_str("volatility sample value is an outlier"),
            Self::DuplicateOrOutOfOrderData => {
                formatter.write_str("volatility sample sequence is duplicated or old")
            }
            Self::EventTimeOutOfOrder => {
                formatter.write_str("volatility sample event time is out of order")
            }
            Self::ExtremeVolatility => {
                formatter.write_str("volatility exceeds the configured limit")
            }
            Self::InvalidPolicy => formatter.write_str("volatility policy is invalid"),
        }
    }
}

impl core::error::Error for VolatilityError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecisionOperationalState {
    Ready,
    Monitoring,
    Init,
    Entering,
    InPosition,
    Exiting,
    Error,
    Locked,
}

impl DecisionOperationalState {
    pub const fn allows_entry_evaluation(self) -> bool {
        matches!(self, Self::Ready | Self::Monitoring)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecisionOperationalMode {
    Simulation,
    PaperTrading,
    LiveTrading,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DecisionFeatureFlags {
    pub enable_live_trading: bool,
    pub enable_real_orders: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EntryRuleInput {
    pub order_flow_imbalance_scaled: i128,
    pub cumulative_volume_delta_scaled: i128,
    pub cross_market_delta_abs_scaled: u128,
    pub volatility_std_dev_scaled: u128,
    pub observed_latency_ms: u64,
    pub state: DecisionOperationalState,
    pub mode: DecisionOperationalMode,
    pub flags: DecisionFeatureFlags,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EntryRulePolicy {
    pub min_abs_order_flow_imbalance_scaled: u128,
    pub min_abs_cumulative_volume_delta_scaled: u128,
    pub max_latency_ms: u64,
    pub allow_paper_trading: bool,
    pub allow_simulation: bool,
}

impl EntryRulePolicy {
    pub const DEFAULT_SAFE: Self = Self {
        min_abs_order_flow_imbalance_scaled: 1,
        min_abs_cumulative_volume_delta_scaled: 1,
        max_latency_ms: 50,
        allow_paper_trading: true,
        allow_simulation: true,
    };

    pub const fn validate(self) -> Result<(), EntryRuleError> {
        if self.min_abs_order_flow_imbalance_scaled == 0
            || self.min_abs_cumulative_volume_delta_scaled == 0
            || self.max_latency_ms == 0
        {
            return Err(EntryRuleError::InvalidPolicy);
        }

        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntrySignalDirection {
    Long,
    Short,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EntrySignal {
    pub direction: EntrySignalDirection,
    pub order_flow_imbalance_scaled: i128,
    pub cumulative_volume_delta_scaled: i128,
    pub cross_market_delta_abs_scaled: u128,
    pub volatility_std_dev_scaled: u128,
    pub observed_latency_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryRuleError {
    InvalidPolicy,
    OrderFlowImbalanceBelowThreshold,
    CumulativeVolumeDeltaBelowThreshold,
    SignalDirectionMismatch,
    DeltaNotAboveVolatility,
    LatencyExceeded,
    StateDoesNotAllowEntry,
    ModeDoesNotAllowEntry,
    LiveTradingBlocked,
    RealOrdersFlagEnabled,
}

impl EntryRuleError {
    pub const fn blocks_entry(self) -> bool {
        true
    }
}

impl fmt::Display for EntryRuleError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPolicy => formatter.write_str("entry rule policy is invalid"),
            Self::OrderFlowImbalanceBelowThreshold => {
                formatter.write_str("entry rule OFI is below threshold")
            }
            Self::CumulativeVolumeDeltaBelowThreshold => {
                formatter.write_str("entry rule CVD is below threshold")
            }
            Self::SignalDirectionMismatch => {
                formatter.write_str("entry rule signal directions are inconsistent")
            }
            Self::DeltaNotAboveVolatility => {
                formatter.write_str("entry rule delta is not above volatility")
            }
            Self::LatencyExceeded => formatter.write_str("entry rule latency exceeded"),
            Self::StateDoesNotAllowEntry => {
                formatter.write_str("entry rule state does not allow entry")
            }
            Self::ModeDoesNotAllowEntry => {
                formatter.write_str("entry rule mode does not allow entry")
            }
            Self::LiveTradingBlocked => {
                formatter.write_str("entry rule blocks LIVE_TRADING in this phase")
            }
            Self::RealOrdersFlagEnabled => {
                formatter.write_str("entry rule blocks real order flag in this phase")
            }
        }
    }
}

impl core::error::Error for EntryRuleError {}

pub fn evaluate_entry_rule(
    input: EntryRuleInput,
    policy: EntryRulePolicy,
) -> Result<EntrySignal, EntryRuleError> {
    policy.validate()?;

    if input.flags.enable_real_orders {
        return Err(EntryRuleError::RealOrdersFlagEnabled);
    }

    match input.mode {
        DecisionOperationalMode::Simulation if policy.allow_simulation => {}
        DecisionOperationalMode::PaperTrading if policy.allow_paper_trading => {}
        DecisionOperationalMode::LiveTrading => return Err(EntryRuleError::LiveTradingBlocked),
        DecisionOperationalMode::Simulation | DecisionOperationalMode::PaperTrading => {
            return Err(EntryRuleError::ModeDoesNotAllowEntry);
        }
    }

    if input.flags.enable_live_trading {
        return Err(EntryRuleError::LiveTradingBlocked);
    }

    if !input.state.allows_entry_evaluation() {
        return Err(EntryRuleError::StateDoesNotAllowEntry);
    }

    if input.observed_latency_ms > policy.max_latency_ms {
        return Err(EntryRuleError::LatencyExceeded);
    }

    if input.order_flow_imbalance_scaled.unsigned_abs() < policy.min_abs_order_flow_imbalance_scaled
    {
        return Err(EntryRuleError::OrderFlowImbalanceBelowThreshold);
    }

    if input.cumulative_volume_delta_scaled.unsigned_abs()
        < policy.min_abs_cumulative_volume_delta_scaled
    {
        return Err(EntryRuleError::CumulativeVolumeDeltaBelowThreshold);
    }

    if input.order_flow_imbalance_scaled.signum() != input.cumulative_volume_delta_scaled.signum() {
        return Err(EntryRuleError::SignalDirectionMismatch);
    }

    if input.cross_market_delta_abs_scaled <= input.volatility_std_dev_scaled {
        return Err(EntryRuleError::DeltaNotAboveVolatility);
    }

    let direction = if input.order_flow_imbalance_scaled > 0 {
        EntrySignalDirection::Long
    } else {
        EntrySignalDirection::Short
    };

    Ok(EntrySignal {
        direction,
        order_flow_imbalance_scaled: input.order_flow_imbalance_scaled,
        cumulative_volume_delta_scaled: input.cumulative_volume_delta_scaled,
        cross_market_delta_abs_scaled: input.cross_market_delta_abs_scaled,
        volatility_std_dev_scaled: input.volatility_std_dev_scaled,
        observed_latency_ms: input.observed_latency_ms,
    })
}

pub fn calculate_standard_deviation_volatility(
    samples: &[VolatilitySample],
    policy: VolatilityPolicy,
) -> Result<Volatility, VolatilityError> {
    policy.validate()?;

    if samples.is_empty() {
        return Err(VolatilityError::EmptyWindow);
    }

    if samples.len() < policy.min_samples {
        return Err(VolatilityError::InsufficientSamples);
    }

    for sample in samples {
        sample.validate(policy)?;
    }

    for pair in samples.windows(2) {
        let previous = pair[0];
        let current = pair[1];

        if current.sequence <= previous.sequence {
            return Err(VolatilityError::DuplicateOrOutOfOrderData);
        }

        if current.event_time_unix_ms < previous.event_time_unix_ms {
            return Err(VolatilityError::EventTimeOutOfOrder);
        }
    }

    let count = samples.len() as i128;
    let sum = samples
        .iter()
        .fold(0_i128, |total, sample| total + sample.value_scaled);
    let mean = sum / count;

    let squared_distance_sum = samples.iter().fold(0_u128, |total, sample| {
        let distance = sample.value_scaled - mean;
        total + distance.unsigned_abs() * distance.unsigned_abs()
    });
    let variance = squared_distance_sum / samples.len() as u128;
    let std_dev = integer_sqrt(variance);

    if std_dev > policy.max_std_dev_scaled {
        return Err(VolatilityError::ExtremeVolatility);
    }

    Ok(Volatility {
        mean_scaled: mean,
        variance_scaled: variance,
        std_dev_scaled: std_dev,
        samples_used: samples.len(),
        first_sequence: samples[0].sequence,
        last_sequence: samples[samples.len() - 1].sequence,
    })
}

fn integer_sqrt(value: u128) -> u128 {
    if value < 2 {
        return value;
    }

    let mut left = 1_u128;
    let mut right = value / 2 + 1;
    let mut answer = 1_u128;

    while left <= right {
        let mid = left + (right - left) / 2;

        if mid <= value / mid {
            answer = mid;
            left = mid + 1;
        } else {
            right = mid - 1;
        }
    }

    answer
}

pub fn calculate_cross_market_delta(
    input: CrossMarketDeltaInput,
    policy: CrossMarketDeltaPolicy,
) -> Result<CrossMarketDelta, CrossMarketDeltaError> {
    input.validate(policy)?;

    let value = input.polymarket_price_scaled as i128 - input.binance_price_scaled as i128;

    Ok(CrossMarketDelta {
        value_scaled: value,
        absolute_value_scaled: value.unsigned_abs(),
        binance_price_scaled: input.binance_price_scaled,
        polymarket_price_scaled: input.polymarket_price_scaled,
        timestamp_skew_ms: timestamp_skew_ms(
            input.binance_event_time_unix_ms,
            input.polymarket_event_time_unix_ms,
        ),
    })
}

fn timestamp_skew_ms(left: u64, right: u64) -> u64 {
    left.abs_diff(right)
}

pub fn calculate_cumulative_volume_delta(
    trades: &[TradeSample],
    policy: CumulativeVolumeDeltaPolicy,
) -> Result<CumulativeVolumeDelta, CumulativeVolumeDeltaError> {
    policy.validate()?;

    if trades.is_empty() {
        return Err(CumulativeVolumeDeltaError::EmptyWindow);
    }

    let mut buy_volume = 0_u128;
    let mut sell_volume = 0_u128;
    let mut total = 0_i128;

    for trade in trades {
        trade.validate(policy)?;
    }

    for pair in trades.windows(2) {
        let previous = pair[0];
        let current = pair[1];

        if current.sequence <= previous.sequence {
            return Err(CumulativeVolumeDeltaError::DuplicateOrOutOfOrderData);
        }

        if current.event_time_unix_ms < previous.event_time_unix_ms {
            return Err(CumulativeVolumeDeltaError::EventTimeOutOfOrder);
        }
    }

    for trade in trades {
        match trade.side {
            TradeSide::Buy => {
                buy_volume += trade.volume_scaled as u128;
                total += trade.volume_scaled as i128;
            }
            TradeSide::Sell => {
                sell_volume += trade.volume_scaled as u128;
                total -= trade.volume_scaled as i128;
            }
            TradeSide::Unknown => unreachable!("unknown side is rejected by validation"),
        }
    }

    Ok(CumulativeVolumeDelta {
        value_scaled: total,
        buy_volume_scaled: buy_volume,
        sell_volume_scaled: sell_volume,
        trades_used: trades.len(),
        first_sequence: trades[0].sequence,
        last_sequence: trades[trades.len() - 1].sequence,
    })
}

pub fn calculate_order_flow_imbalance(
    samples: &[BestBidAskSample],
    policy: OrderFlowImbalancePolicy,
) -> Result<OrderFlowImbalance, OrderFlowImbalanceError> {
    policy.validate()?;

    if samples.is_empty() {
        return Err(OrderFlowImbalanceError::EmptyWindow);
    }

    if samples.len() < 2 {
        return Err(OrderFlowImbalanceError::InsufficientWindow);
    }

    for sample in samples {
        sample.validate(policy)?;
    }

    let mut total = 0_i128;

    for pair in samples.windows(2) {
        let previous = pair[0];
        let current = pair[1];

        if current.sequence <= previous.sequence {
            return Err(OrderFlowImbalanceError::DuplicateOrOutOfOrderData);
        }

        if current.event_time_unix_ms < previous.event_time_unix_ms {
            return Err(OrderFlowImbalanceError::EventTimeOutOfOrder);
        }

        total += best_bid_ask_ofi_delta(previous, current);
    }

    Ok(OrderFlowImbalance {
        value_scaled: total,
        samples_used: samples.len(),
        first_sequence: samples[0].sequence,
        last_sequence: samples[samples.len() - 1].sequence,
    })
}

fn best_bid_ask_ofi_delta(previous: BestBidAskSample, current: BestBidAskSample) -> i128 {
    let bid_contribution = match current.bid_price_scaled.cmp(&previous.bid_price_scaled) {
        core::cmp::Ordering::Greater => current.bid_size_scaled as i128,
        core::cmp::Ordering::Equal => {
            current.bid_size_scaled as i128 - previous.bid_size_scaled as i128
        }
        core::cmp::Ordering::Less => -(previous.bid_size_scaled as i128),
    };

    let ask_contribution = match current.ask_price_scaled.cmp(&previous.ask_price_scaled) {
        core::cmp::Ordering::Less => -(current.ask_size_scaled as i128),
        core::cmp::Ordering::Equal => {
            previous.ask_size_scaled as i128 - current.ask_size_scaled as i128
        }
        core::cmp::Ordering::Greater => previous.ask_size_scaled as i128,
    };

    bid_contribution + ask_contribution
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecisionLatencyScenario {
    LargeWindow,
    OutlierFiltered,
    ConcurrentLoad,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DecisionLatencyPolicy {
    pub max_decision_time_ms: u64,
    pub max_window_samples: usize,
    pub max_outliers_filtered: usize,
    pub max_concurrent_decisions: usize,
    pub max_ingestion_block_ms: u64,
    pub max_execution_block_ms: u64,
}

impl DecisionLatencyPolicy {
    pub const DEFAULT_SAFE: Self = Self {
        max_decision_time_ms: 25,
        max_window_samples: 50_000,
        max_outliers_filtered: 500,
        max_concurrent_decisions: 16,
        max_ingestion_block_ms: 0,
        max_execution_block_ms: 0,
    };

    pub const fn validate(self) -> Result<(), DecisionLatencyError> {
        if self.max_decision_time_ms == 0
            || self.max_window_samples == 0
            || self.max_concurrent_decisions == 0
        {
            return Err(DecisionLatencyError::InvalidPolicy);
        }

        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DecisionLatencyObservation {
    pub scenario: DecisionLatencyScenario,
    pub decision_time_ms: u64,
    pub window_samples: usize,
    pub outliers_filtered: usize,
    pub concurrent_decisions: usize,
    pub ingestion_blocked_ms: u64,
    pub execution_blocked_ms: u64,
}

impl DecisionLatencyObservation {
    pub const fn validate(self, policy: DecisionLatencyPolicy) -> Result<(), DecisionLatencyError> {
        if self.decision_time_ms == 0 || self.concurrent_decisions == 0 {
            return Err(DecisionLatencyError::MissingObservation);
        }

        if self.window_samples == 0 {
            return Err(DecisionLatencyError::EmptyWindow);
        }

        if self.window_samples > policy.max_window_samples {
            return Err(DecisionLatencyError::WindowTooLarge);
        }

        if self.outliers_filtered > policy.max_outliers_filtered {
            return Err(DecisionLatencyError::OutlierBudgetExceeded);
        }

        if self.concurrent_decisions > policy.max_concurrent_decisions {
            return Err(DecisionLatencyError::ConcurrentLoadExceeded);
        }

        if self.ingestion_blocked_ms > policy.max_ingestion_block_ms {
            return Err(DecisionLatencyError::IngestionBlocked);
        }

        if self.execution_blocked_ms > policy.max_execution_block_ms {
            return Err(DecisionLatencyError::ExecutionBlocked);
        }

        if self.decision_time_ms > policy.max_decision_time_ms {
            return Err(DecisionLatencyError::DecisionDelayedDiscarded);
        }

        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DecisionLatencyInput<'a> {
    pub observations: &'a [DecisionLatencyObservation],
    pub policy: DecisionLatencyPolicy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecisionLatencyAction {
    AcceptDecision,
    DiscardDelayedDecision,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DecisionLatencyReport {
    pub action: DecisionLatencyAction,
    pub observations_used: usize,
    pub max_decision_time_ms: u64,
    pub max_window_samples: usize,
    pub max_outliers_filtered: usize,
    pub max_concurrent_decisions: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecisionLatencyError {
    EmptyObservationSet,
    MissingObservation,
    EmptyWindow,
    WindowTooLarge,
    OutlierBudgetExceeded,
    ConcurrentLoadExceeded,
    IngestionBlocked,
    ExecutionBlocked,
    DecisionDelayedDiscarded,
    InvalidPolicy,
}

impl DecisionLatencyError {
    pub const fn discards_decision(self) -> bool {
        matches!(
            self,
            Self::DecisionDelayedDiscarded
                | Self::IngestionBlocked
                | Self::ExecutionBlocked
                | Self::ConcurrentLoadExceeded
        )
    }

    pub const fn action(self) -> DecisionLatencyAction {
        if self.discards_decision() {
            DecisionLatencyAction::DiscardDelayedDecision
        } else {
            DecisionLatencyAction::AcceptDecision
        }
    }
}

impl fmt::Display for DecisionLatencyError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyObservationSet => {
                formatter.write_str("decision latency observation set is empty")
            }
            Self::MissingObservation => {
                formatter.write_str("decision latency observation is missing")
            }
            Self::EmptyWindow => formatter.write_str("decision latency window is empty"),
            Self::WindowTooLarge => formatter.write_str("decision latency window is too large"),
            Self::OutlierBudgetExceeded => {
                formatter.write_str("decision latency outlier budget exceeded")
            }
            Self::ConcurrentLoadExceeded => {
                formatter.write_str("decision latency concurrent load exceeded")
            }
            Self::IngestionBlocked => formatter.write_str("decision latency blocked ingestion"),
            Self::ExecutionBlocked => formatter.write_str("decision latency blocked execution"),
            Self::DecisionDelayedDiscarded => {
                formatter.write_str("decision latency exceeded the configured limit")
            }
            Self::InvalidPolicy => formatter.write_str("decision latency policy is invalid"),
        }
    }
}

impl core::error::Error for DecisionLatencyError {}

pub fn measure_decision_latency(
    input: DecisionLatencyInput<'_>,
) -> Result<DecisionLatencyReport, DecisionLatencyError> {
    input.policy.validate()?;

    if input.observations.is_empty() {
        return Err(DecisionLatencyError::EmptyObservationSet);
    }

    let mut max_decision_time_ms = 0;
    let mut max_window_samples = 0;
    let mut max_outliers_filtered = 0;
    let mut max_concurrent_decisions = 0;

    for observation in input.observations {
        observation.validate(input.policy)?;
        max_decision_time_ms = max_decision_time_ms.max(observation.decision_time_ms);
        max_window_samples = max_window_samples.max(observation.window_samples);
        max_outliers_filtered = max_outliers_filtered.max(observation.outliers_filtered);
        max_concurrent_decisions = max_concurrent_decisions.max(observation.concurrent_decisions);
    }

    Ok(DecisionLatencyReport {
        action: DecisionLatencyAction::AcceptDecision,
        observations_used: input.observations.len(),
        max_decision_time_ms,
        max_window_samples,
        max_outliers_filtered,
        max_concurrent_decisions,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(sequence: u64) -> BestBidAskSample {
        BestBidAskSample {
            event_time_unix_ms: 1_777_000_000_000 + sequence,
            received_at_unix_ms: 1_777_000_000_010 + sequence,
            sequence,
            bid_price_scaled: 500_000,
            bid_size_scaled: 10_000_000,
            ask_price_scaled: 510_000,
            ask_size_scaled: 12_000_000,
        }
    }

    fn trade(sequence: u64, side: TradeSide, volume_scaled: u64) -> TradeSample {
        TradeSample {
            event_time_unix_ms: 1_777_100_000_000 + sequence,
            received_at_unix_ms: 1_777_100_000_010 + sequence,
            sequence,
            volume_scaled,
            side,
        }
    }

    fn cross_market_input() -> CrossMarketDeltaInput {
        CrossMarketDeltaInput {
            binance_event_time_unix_ms: 1_777_200_000_000,
            binance_received_at_unix_ms: 1_777_200_000_020,
            binance_price_scaled: 500_000,
            polymarket_event_time_unix_ms: 1_777_200_000_050,
            polymarket_received_at_unix_ms: 1_777_200_000_070,
            polymarket_price_scaled: 512_000,
            polymarket_bid_price_scaled: 510_000,
            polymarket_ask_price_scaled: 514_000,
            polymarket_bid_size_scaled: 5_000_000,
            polymarket_ask_size_scaled: 6_000_000,
        }
    }

    fn volatility_sample(sequence: u64, value_scaled: i128) -> VolatilitySample {
        VolatilitySample {
            event_time_unix_ms: 1_777_300_000_000 + sequence,
            sequence,
            value_scaled,
        }
    }

    fn entry_input() -> EntryRuleInput {
        EntryRuleInput {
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
        }
    }

    fn decision_latency_observation(
        scenario: DecisionLatencyScenario,
    ) -> DecisionLatencyObservation {
        DecisionLatencyObservation {
            scenario,
            decision_time_ms: 10,
            window_samples: 1_000,
            outliers_filtered: 10,
            concurrent_decisions: 2,
            ingestion_blocked_ms: 0,
            execution_blocked_ms: 0,
        }
    }

    #[test]
    fn calculates_positive_order_flow_imbalance_for_bid_improvement() {
        let previous = sample(1);
        let mut current = sample(2);
        current.bid_price_scaled = 501_000;
        current.bid_size_scaled = 11_000_000;
        current.ask_size_scaled = 10_000_000;

        let ofi = calculate_order_flow_imbalance(
            &[previous, current],
            OrderFlowImbalancePolicy::DEFAULT_SAFE,
        )
        .unwrap();

        assert_eq!(ofi.value_scaled, 13_000_000);
        assert_eq!(ofi.samples_used, 2);
        assert_eq!(ofi.first_sequence, 1);
        assert_eq!(ofi.last_sequence, 2);
    }

    #[test]
    fn calculates_negative_order_flow_imbalance_for_ask_improvement() {
        let previous = sample(1);
        let mut current = sample(2);
        current.ask_price_scaled = 509_000;
        current.ask_size_scaled = 15_000_000;

        let ofi = calculate_order_flow_imbalance(
            &[previous, current],
            OrderFlowImbalancePolicy::DEFAULT_SAFE,
        )
        .unwrap();

        assert_eq!(ofi.value_scaled, -15_000_000);
    }

    #[test]
    fn rejects_empty_window() {
        let error = calculate_order_flow_imbalance(&[], OrderFlowImbalancePolicy::DEFAULT_SAFE)
            .unwrap_err();

        assert_eq!(error, OrderFlowImbalanceError::EmptyWindow);
        assert!(error.blocks_signal());
    }

    #[test]
    fn rejects_single_sample_window() {
        let error =
            calculate_order_flow_imbalance(&[sample(1)], OrderFlowImbalancePolicy::DEFAULT_SAFE)
                .unwrap_err();

        assert_eq!(error, OrderFlowImbalanceError::InsufficientWindow);
    }

    #[test]
    fn rejects_duplicate_sequence() {
        let error = calculate_order_flow_imbalance(
            &[sample(1), sample(1)],
            OrderFlowImbalancePolicy::DEFAULT_SAFE,
        )
        .unwrap_err();

        assert_eq!(error, OrderFlowImbalanceError::DuplicateOrOutOfOrderData);
    }

    #[test]
    fn rejects_event_time_out_of_order() {
        let previous = sample(1);
        let mut current = sample(2);
        current.event_time_unix_ms = previous.event_time_unix_ms - 1;
        current.received_at_unix_ms = previous.received_at_unix_ms;

        let error = calculate_order_flow_imbalance(
            &[previous, current],
            OrderFlowImbalancePolicy::DEFAULT_SAFE,
        )
        .unwrap_err();

        assert_eq!(error, OrderFlowImbalanceError::EventTimeOutOfOrder);
    }

    #[test]
    fn rejects_delayed_sample() {
        let mut delayed = sample(1);
        delayed.received_at_unix_ms = delayed.event_time_unix_ms + 251;

        let error = calculate_order_flow_imbalance(
            &[delayed, sample(2)],
            OrderFlowImbalancePolicy::DEFAULT_SAFE,
        )
        .unwrap_err();

        assert_eq!(error, OrderFlowImbalanceError::DelayedData);
    }

    #[test]
    fn rejects_outlier_book_size() {
        let mut outlier = sample(2);
        outlier.bid_size_scaled = OrderFlowImbalancePolicy::DEFAULT_SAFE.max_book_size_scaled + 1;

        let error = calculate_order_flow_imbalance(
            &[sample(1), outlier],
            OrderFlowImbalancePolicy::DEFAULT_SAFE,
        )
        .unwrap_err();

        assert_eq!(error, OrderFlowImbalanceError::OutlierBookSize);
    }

    #[test]
    fn rejects_crossed_book() {
        let mut crossed = sample(1);
        crossed.bid_price_scaled = crossed.ask_price_scaled;

        let error = calculate_order_flow_imbalance(
            &[crossed, sample(2)],
            OrderFlowImbalancePolicy::DEFAULT_SAFE,
        )
        .unwrap_err();

        assert_eq!(error, OrderFlowImbalanceError::CrossedBook);
    }

    #[test]
    fn calculates_positive_cumulative_volume_delta() {
        let cvd = calculate_cumulative_volume_delta(
            &[
                trade(1, TradeSide::Buy, 10_000_000),
                trade(2, TradeSide::Sell, 4_000_000),
                trade(3, TradeSide::Buy, 2_000_000),
            ],
            CumulativeVolumeDeltaPolicy::DEFAULT_SAFE,
        )
        .unwrap();

        assert_eq!(cvd.value_scaled, 8_000_000);
        assert_eq!(cvd.buy_volume_scaled, 12_000_000);
        assert_eq!(cvd.sell_volume_scaled, 4_000_000);
        assert_eq!(cvd.trades_used, 3);
        assert_eq!(cvd.first_sequence, 1);
        assert_eq!(cvd.last_sequence, 3);
    }

    #[test]
    fn calculates_negative_cumulative_volume_delta() {
        let cvd = calculate_cumulative_volume_delta(
            &[
                trade(1, TradeSide::Sell, 9_000_000),
                trade(2, TradeSide::Buy, 1_000_000),
            ],
            CumulativeVolumeDeltaPolicy::DEFAULT_SAFE,
        )
        .unwrap();

        assert_eq!(cvd.value_scaled, -8_000_000);
    }

    #[test]
    fn rejects_empty_cvd_window() {
        let error =
            calculate_cumulative_volume_delta(&[], CumulativeVolumeDeltaPolicy::DEFAULT_SAFE)
                .unwrap_err();

        assert_eq!(error, CumulativeVolumeDeltaError::EmptyWindow);
        assert!(error.blocks_signal());
    }

    #[test]
    fn rejects_zero_volume_trade() {
        let error = calculate_cumulative_volume_delta(
            &[trade(1, TradeSide::Buy, 0)],
            CumulativeVolumeDeltaPolicy::DEFAULT_SAFE,
        )
        .unwrap_err();

        assert_eq!(error, CumulativeVolumeDeltaError::ZeroVolume);
    }

    #[test]
    fn rejects_unknown_trade_side() {
        let error = calculate_cumulative_volume_delta(
            &[trade(1, TradeSide::Unknown, 1_000_000)],
            CumulativeVolumeDeltaPolicy::DEFAULT_SAFE,
        )
        .unwrap_err();

        assert_eq!(error, CumulativeVolumeDeltaError::UnknownSide);
    }

    #[test]
    fn rejects_duplicate_cvd_trade_sequence() {
        let error = calculate_cumulative_volume_delta(
            &[
                trade(1, TradeSide::Buy, 1_000_000),
                trade(1, TradeSide::Sell, 1_000_000),
            ],
            CumulativeVolumeDeltaPolicy::DEFAULT_SAFE,
        )
        .unwrap_err();

        assert_eq!(error, CumulativeVolumeDeltaError::DuplicateOrOutOfOrderData);
    }

    #[test]
    fn rejects_out_of_order_cvd_event_time() {
        let previous = trade(1, TradeSide::Buy, 1_000_000);
        let mut current = trade(2, TradeSide::Sell, 1_000_000);
        current.event_time_unix_ms = previous.event_time_unix_ms - 1;
        current.received_at_unix_ms = previous.received_at_unix_ms;

        let error = calculate_cumulative_volume_delta(
            &[previous, current],
            CumulativeVolumeDeltaPolicy::DEFAULT_SAFE,
        )
        .unwrap_err();

        assert_eq!(error, CumulativeVolumeDeltaError::EventTimeOutOfOrder);
    }

    #[test]
    fn rejects_delayed_cvd_trade() {
        let mut delayed = trade(1, TradeSide::Buy, 1_000_000);
        delayed.received_at_unix_ms = delayed.event_time_unix_ms + 251;

        let error = calculate_cumulative_volume_delta(
            &[delayed],
            CumulativeVolumeDeltaPolicy::DEFAULT_SAFE,
        )
        .unwrap_err();

        assert_eq!(error, CumulativeVolumeDeltaError::DelayedData);
    }

    #[test]
    fn rejects_outlier_cvd_volume() {
        let error = calculate_cumulative_volume_delta(
            &[trade(
                1,
                TradeSide::Buy,
                CumulativeVolumeDeltaPolicy::DEFAULT_SAFE.max_trade_volume_scaled + 1,
            )],
            CumulativeVolumeDeltaPolicy::DEFAULT_SAFE,
        )
        .unwrap_err();

        assert_eq!(error, CumulativeVolumeDeltaError::OutlierVolume);
    }

    #[test]
    fn calculates_positive_cross_market_delta() {
        let delta = calculate_cross_market_delta(
            cross_market_input(),
            CrossMarketDeltaPolicy::DEFAULT_SAFE,
        )
        .unwrap();

        assert_eq!(delta.value_scaled, 12_000);
        assert_eq!(delta.absolute_value_scaled, 12_000);
        assert_eq!(delta.binance_price_scaled, 500_000);
        assert_eq!(delta.polymarket_price_scaled, 512_000);
        assert_eq!(delta.timestamp_skew_ms, 50);
    }

    #[test]
    fn calculates_negative_cross_market_delta() {
        let mut input = cross_market_input();
        input.polymarket_price_scaled = 490_000;

        let delta =
            calculate_cross_market_delta(input, CrossMarketDeltaPolicy::DEFAULT_SAFE).unwrap();

        assert_eq!(delta.value_scaled, -10_000);
        assert_eq!(delta.absolute_value_scaled, 10_000);
    }

    #[test]
    fn rejects_delayed_binance_source_for_cross_market_delta() {
        let mut input = cross_market_input();
        input.binance_received_at_unix_ms = input.binance_event_time_unix_ms + 251;

        let error =
            calculate_cross_market_delta(input, CrossMarketDeltaPolicy::DEFAULT_SAFE).unwrap_err();

        assert_eq!(
            error,
            CrossMarketDeltaError::DelayedSource {
                source: CrossMarketSource::Binance
            }
        );
        assert!(error.blocks_signal());
    }

    #[test]
    fn rejects_delayed_polymarket_source_for_cross_market_delta() {
        let mut input = cross_market_input();
        input.polymarket_received_at_unix_ms = input.polymarket_event_time_unix_ms + 251;

        let error =
            calculate_cross_market_delta(input, CrossMarketDeltaPolicy::DEFAULT_SAFE).unwrap_err();

        assert_eq!(
            error,
            CrossMarketDeltaError::DelayedSource {
                source: CrossMarketSource::Polymarket
            }
        );
    }

    #[test]
    fn rejects_timestamp_skew_for_cross_market_delta() {
        let mut input = cross_market_input();
        input.polymarket_event_time_unix_ms = input.binance_event_time_unix_ms + 501;
        input.polymarket_received_at_unix_ms = input.polymarket_event_time_unix_ms + 1;

        let error =
            calculate_cross_market_delta(input, CrossMarketDeltaPolicy::DEFAULT_SAFE).unwrap_err();

        assert_eq!(error, CrossMarketDeltaError::TimestampSkewExceeded);
    }

    #[test]
    fn rejects_abnormal_polymarket_spread_for_cross_market_delta() {
        let mut input = cross_market_input();
        input.polymarket_ask_price_scaled = input.polymarket_bid_price_scaled
            + CrossMarketDeltaPolicy::DEFAULT_SAFE.max_polymarket_spread_scaled
            + 1;

        let error =
            calculate_cross_market_delta(input, CrossMarketDeltaPolicy::DEFAULT_SAFE).unwrap_err();

        assert_eq!(error, CrossMarketDeltaError::AbnormalPolymarketSpread);
    }

    #[test]
    fn rejects_crossed_polymarket_book_for_cross_market_delta() {
        let mut input = cross_market_input();
        input.polymarket_bid_price_scaled = input.polymarket_ask_price_scaled;

        let error =
            calculate_cross_market_delta(input, CrossMarketDeltaPolicy::DEFAULT_SAFE).unwrap_err();

        assert_eq!(error, CrossMarketDeltaError::CrossedPolymarketBook);
    }

    #[test]
    fn rejects_insufficient_polymarket_liquidity_for_cross_market_delta() {
        let mut input = cross_market_input();
        input.polymarket_bid_size_scaled =
            CrossMarketDeltaPolicy::DEFAULT_SAFE.min_polymarket_liquidity_scaled - 1;

        let error =
            calculate_cross_market_delta(input, CrossMarketDeltaPolicy::DEFAULT_SAFE).unwrap_err();

        assert_eq!(
            error,
            CrossMarketDeltaError::InsufficientPolymarketLiquidity
        );
    }

    #[test]
    fn rejects_missing_price_for_cross_market_delta() {
        let mut input = cross_market_input();
        input.binance_price_scaled = 0;

        let error =
            calculate_cross_market_delta(input, CrossMarketDeltaPolicy::DEFAULT_SAFE).unwrap_err();

        assert_eq!(error, CrossMarketDeltaError::MissingPrice);
    }

    #[test]
    fn calculates_standard_deviation_volatility() {
        let volatility = calculate_standard_deviation_volatility(
            &[
                volatility_sample(1, 10_000),
                volatility_sample(2, 12_000),
                volatility_sample(3, 14_000),
            ],
            VolatilityPolicy::DEFAULT_SAFE,
        )
        .unwrap();

        assert_eq!(volatility.mean_scaled, 12_000);
        assert_eq!(volatility.variance_scaled, 2_666_666);
        assert_eq!(volatility.std_dev_scaled, 1_632);
        assert_eq!(volatility.samples_used, 3);
        assert_eq!(volatility.first_sequence, 1);
        assert_eq!(volatility.last_sequence, 3);
    }

    #[test]
    fn calculates_volatility_with_negative_values() {
        let volatility = calculate_standard_deviation_volatility(
            &[
                volatility_sample(1, -10_000),
                volatility_sample(2, 0),
                volatility_sample(3, 10_000),
            ],
            VolatilityPolicy::DEFAULT_SAFE,
        )
        .unwrap();

        assert_eq!(volatility.mean_scaled, 0);
        assert_eq!(volatility.std_dev_scaled, 8_164);
    }

    #[test]
    fn rejects_empty_volatility_window() {
        let error = calculate_standard_deviation_volatility(&[], VolatilityPolicy::DEFAULT_SAFE)
            .unwrap_err();

        assert_eq!(error, VolatilityError::EmptyWindow);
        assert!(error.blocks_signal());
    }

    #[test]
    fn rejects_insufficient_volatility_samples() {
        let error = calculate_standard_deviation_volatility(
            &[volatility_sample(1, 10_000), volatility_sample(2, 11_000)],
            VolatilityPolicy::DEFAULT_SAFE,
        )
        .unwrap_err();

        assert_eq!(error, VolatilityError::InsufficientSamples);
    }

    #[test]
    fn rejects_volatility_outlier_value() {
        let error = calculate_standard_deviation_volatility(
            &[
                volatility_sample(1, 10_000),
                volatility_sample(2, 11_000),
                volatility_sample(
                    3,
                    (VolatilityPolicy::DEFAULT_SAFE.max_abs_value_scaled + 1) as i128,
                ),
            ],
            VolatilityPolicy::DEFAULT_SAFE,
        )
        .unwrap_err();

        assert_eq!(error, VolatilityError::OutlierValue);
    }

    #[test]
    fn rejects_duplicate_volatility_sequence() {
        let error = calculate_standard_deviation_volatility(
            &[
                volatility_sample(1, 10_000),
                volatility_sample(1, 11_000),
                volatility_sample(2, 12_000),
            ],
            VolatilityPolicy::DEFAULT_SAFE,
        )
        .unwrap_err();

        assert_eq!(error, VolatilityError::DuplicateOrOutOfOrderData);
    }

    #[test]
    fn rejects_out_of_order_volatility_event_time() {
        let previous = volatility_sample(1, 10_000);
        let mut current = volatility_sample(2, 11_000);
        current.event_time_unix_ms = previous.event_time_unix_ms - 1;

        let error = calculate_standard_deviation_volatility(
            &[previous, current, volatility_sample(3, 12_000)],
            VolatilityPolicy::DEFAULT_SAFE,
        )
        .unwrap_err();

        assert_eq!(error, VolatilityError::EventTimeOutOfOrder);
    }

    #[test]
    fn rejects_extreme_volatility() {
        let policy = VolatilityPolicy {
            max_std_dev_scaled: 1_000,
            ..VolatilityPolicy::DEFAULT_SAFE
        };

        let error = calculate_standard_deviation_volatility(
            &[
                volatility_sample(1, -10_000),
                volatility_sample(2, 0),
                volatility_sample(3, 10_000),
            ],
            policy,
        )
        .unwrap_err();

        assert_eq!(error, VolatilityError::ExtremeVolatility);
    }

    #[test]
    fn accepts_entry_rule_when_all_conditions_pass_for_long_signal() {
        let signal = evaluate_entry_rule(entry_input(), EntryRulePolicy::DEFAULT_SAFE).unwrap();

        assert_eq!(signal.direction, EntrySignalDirection::Long);
        assert_eq!(signal.order_flow_imbalance_scaled, 10_000);
        assert_eq!(signal.cumulative_volume_delta_scaled, 8_000);
        assert_eq!(signal.cross_market_delta_abs_scaled, 5_000);
        assert_eq!(signal.volatility_std_dev_scaled, 2_000);
        assert_eq!(signal.observed_latency_ms, 25);
    }

    #[test]
    fn accepts_entry_rule_when_all_conditions_pass_for_short_signal() {
        let input = EntryRuleInput {
            order_flow_imbalance_scaled: -10_000,
            cumulative_volume_delta_scaled: -8_000,
            state: DecisionOperationalState::Monitoring,
            mode: DecisionOperationalMode::PaperTrading,
            ..entry_input()
        };

        let signal = evaluate_entry_rule(input, EntryRulePolicy::DEFAULT_SAFE).unwrap();

        assert_eq!(signal.direction, EntrySignalDirection::Short);
    }

    #[test]
    fn rejects_entry_rule_when_ofi_is_below_threshold() {
        let input = EntryRuleInput {
            order_flow_imbalance_scaled: 0,
            ..entry_input()
        };

        let error = evaluate_entry_rule(input, EntryRulePolicy::DEFAULT_SAFE).unwrap_err();

        assert_eq!(error, EntryRuleError::OrderFlowImbalanceBelowThreshold);
        assert!(error.blocks_entry());
    }

    #[test]
    fn rejects_entry_rule_when_cvd_is_below_threshold() {
        let input = EntryRuleInput {
            cumulative_volume_delta_scaled: 0,
            ..entry_input()
        };

        let error = evaluate_entry_rule(input, EntryRulePolicy::DEFAULT_SAFE).unwrap_err();

        assert_eq!(error, EntryRuleError::CumulativeVolumeDeltaBelowThreshold);
    }

    #[test]
    fn rejects_entry_rule_when_signal_directions_disagree() {
        let input = EntryRuleInput {
            cumulative_volume_delta_scaled: -8_000,
            ..entry_input()
        };

        let error = evaluate_entry_rule(input, EntryRulePolicy::DEFAULT_SAFE).unwrap_err();

        assert_eq!(error, EntryRuleError::SignalDirectionMismatch);
    }

    #[test]
    fn rejects_entry_rule_when_delta_is_not_above_volatility() {
        let input = EntryRuleInput {
            cross_market_delta_abs_scaled: 2_000,
            volatility_std_dev_scaled: 2_000,
            ..entry_input()
        };

        let error = evaluate_entry_rule(input, EntryRulePolicy::DEFAULT_SAFE).unwrap_err();

        assert_eq!(error, EntryRuleError::DeltaNotAboveVolatility);
    }

    #[test]
    fn rejects_entry_rule_when_latency_exceeds_limit() {
        let input = EntryRuleInput {
            observed_latency_ms: EntryRulePolicy::DEFAULT_SAFE.max_latency_ms + 1,
            ..entry_input()
        };

        let error = evaluate_entry_rule(input, EntryRulePolicy::DEFAULT_SAFE).unwrap_err();

        assert_eq!(error, EntryRuleError::LatencyExceeded);
    }

    #[test]
    fn rejects_entry_rule_when_state_does_not_allow_entry() {
        let input = EntryRuleInput {
            state: DecisionOperationalState::InPosition,
            ..entry_input()
        };

        let error = evaluate_entry_rule(input, EntryRulePolicy::DEFAULT_SAFE).unwrap_err();

        assert_eq!(error, EntryRuleError::StateDoesNotAllowEntry);
    }

    #[test]
    fn rejects_entry_rule_when_mode_is_not_allowed_by_policy() {
        let policy = EntryRulePolicy {
            allow_simulation: false,
            ..EntryRulePolicy::DEFAULT_SAFE
        };

        let error = evaluate_entry_rule(entry_input(), policy).unwrap_err();

        assert_eq!(error, EntryRuleError::ModeDoesNotAllowEntry);
    }

    #[test]
    fn rejects_entry_rule_when_live_trading_mode_is_requested() {
        let input = EntryRuleInput {
            mode: DecisionOperationalMode::LiveTrading,
            ..entry_input()
        };

        let error = evaluate_entry_rule(input, EntryRulePolicy::DEFAULT_SAFE).unwrap_err();

        assert_eq!(error, EntryRuleError::LiveTradingBlocked);
    }

    #[test]
    fn rejects_entry_rule_when_live_trading_flag_is_enabled() {
        let input = EntryRuleInput {
            flags: DecisionFeatureFlags {
                enable_live_trading: true,
                enable_real_orders: false,
            },
            ..entry_input()
        };

        let error = evaluate_entry_rule(input, EntryRulePolicy::DEFAULT_SAFE).unwrap_err();

        assert_eq!(error, EntryRuleError::LiveTradingBlocked);
    }

    #[test]
    fn rejects_entry_rule_when_real_orders_flag_is_enabled() {
        let input = EntryRuleInput {
            flags: DecisionFeatureFlags {
                enable_live_trading: false,
                enable_real_orders: true,
            },
            ..entry_input()
        };

        let error = evaluate_entry_rule(input, EntryRulePolicy::DEFAULT_SAFE).unwrap_err();

        assert_eq!(error, EntryRuleError::RealOrdersFlagEnabled);
    }

    #[test]
    fn rejects_entry_rule_when_policy_is_invalid() {
        let policy = EntryRulePolicy {
            min_abs_order_flow_imbalance_scaled: 0,
            ..EntryRulePolicy::DEFAULT_SAFE
        };

        let error = evaluate_entry_rule(entry_input(), policy).unwrap_err();

        assert_eq!(error, EntryRuleError::InvalidPolicy);
    }

    #[test]
    fn accepts_decision_latency_for_large_window_within_policy() {
        let observation = DecisionLatencyObservation {
            scenario: DecisionLatencyScenario::LargeWindow,
            window_samples: DecisionLatencyPolicy::DEFAULT_SAFE.max_window_samples,
            decision_time_ms: DecisionLatencyPolicy::DEFAULT_SAFE.max_decision_time_ms,
            ..decision_latency_observation(DecisionLatencyScenario::LargeWindow)
        };

        let report = measure_decision_latency(DecisionLatencyInput {
            observations: &[observation],
            policy: DecisionLatencyPolicy::DEFAULT_SAFE,
        })
        .unwrap();

        assert_eq!(report.action, DecisionLatencyAction::AcceptDecision);
        assert_eq!(report.observations_used, 1);
        assert_eq!(
            report.max_window_samples,
            DecisionLatencyPolicy::DEFAULT_SAFE.max_window_samples
        );
    }

    #[test]
    fn rejects_decision_latency_when_window_is_too_large() {
        let observation = DecisionLatencyObservation {
            scenario: DecisionLatencyScenario::LargeWindow,
            window_samples: DecisionLatencyPolicy::DEFAULT_SAFE.max_window_samples + 1,
            ..decision_latency_observation(DecisionLatencyScenario::LargeWindow)
        };

        let error = measure_decision_latency(DecisionLatencyInput {
            observations: &[observation],
            policy: DecisionLatencyPolicy::DEFAULT_SAFE,
        })
        .unwrap_err();

        assert_eq!(error, DecisionLatencyError::WindowTooLarge);
    }

    #[test]
    fn accepts_decision_latency_with_filtered_outliers_inside_budget() {
        let observation = DecisionLatencyObservation {
            scenario: DecisionLatencyScenario::OutlierFiltered,
            outliers_filtered: DecisionLatencyPolicy::DEFAULT_SAFE.max_outliers_filtered,
            ..decision_latency_observation(DecisionLatencyScenario::OutlierFiltered)
        };

        let report = measure_decision_latency(DecisionLatencyInput {
            observations: &[observation],
            policy: DecisionLatencyPolicy::DEFAULT_SAFE,
        })
        .unwrap();

        assert_eq!(
            report.max_outliers_filtered,
            DecisionLatencyPolicy::DEFAULT_SAFE.max_outliers_filtered
        );
    }

    #[test]
    fn rejects_decision_latency_when_outlier_budget_is_exceeded() {
        let observation = DecisionLatencyObservation {
            scenario: DecisionLatencyScenario::OutlierFiltered,
            outliers_filtered: DecisionLatencyPolicy::DEFAULT_SAFE.max_outliers_filtered + 1,
            ..decision_latency_observation(DecisionLatencyScenario::OutlierFiltered)
        };

        let error = measure_decision_latency(DecisionLatencyInput {
            observations: &[observation],
            policy: DecisionLatencyPolicy::DEFAULT_SAFE,
        })
        .unwrap_err();

        assert_eq!(error, DecisionLatencyError::OutlierBudgetExceeded);
    }

    #[test]
    fn accepts_decision_latency_under_concurrent_load() {
        let observation = DecisionLatencyObservation {
            scenario: DecisionLatencyScenario::ConcurrentLoad,
            concurrent_decisions: DecisionLatencyPolicy::DEFAULT_SAFE.max_concurrent_decisions,
            ..decision_latency_observation(DecisionLatencyScenario::ConcurrentLoad)
        };

        let report = measure_decision_latency(DecisionLatencyInput {
            observations: &[observation],
            policy: DecisionLatencyPolicy::DEFAULT_SAFE,
        })
        .unwrap();

        assert_eq!(
            report.max_concurrent_decisions,
            DecisionLatencyPolicy::DEFAULT_SAFE.max_concurrent_decisions
        );
    }

    #[test]
    fn rejects_decision_latency_when_concurrent_load_is_exceeded() {
        let observation = DecisionLatencyObservation {
            scenario: DecisionLatencyScenario::ConcurrentLoad,
            concurrent_decisions: DecisionLatencyPolicy::DEFAULT_SAFE.max_concurrent_decisions + 1,
            ..decision_latency_observation(DecisionLatencyScenario::ConcurrentLoad)
        };

        let error = measure_decision_latency(DecisionLatencyInput {
            observations: &[observation],
            policy: DecisionLatencyPolicy::DEFAULT_SAFE,
        })
        .unwrap_err();

        assert_eq!(error, DecisionLatencyError::ConcurrentLoadExceeded);
        assert!(error.discards_decision());
        assert_eq!(
            error.action(),
            DecisionLatencyAction::DiscardDelayedDecision
        );
    }

    #[test]
    fn rejects_decision_latency_when_ingestion_is_blocked() {
        let observation = DecisionLatencyObservation {
            ingestion_blocked_ms: 1,
            ..decision_latency_observation(DecisionLatencyScenario::LargeWindow)
        };

        let error = measure_decision_latency(DecisionLatencyInput {
            observations: &[observation],
            policy: DecisionLatencyPolicy::DEFAULT_SAFE,
        })
        .unwrap_err();

        assert_eq!(error, DecisionLatencyError::IngestionBlocked);
        assert!(error.discards_decision());
    }

    #[test]
    fn rejects_decision_latency_when_execution_is_blocked() {
        let observation = DecisionLatencyObservation {
            execution_blocked_ms: 1,
            ..decision_latency_observation(DecisionLatencyScenario::LargeWindow)
        };

        let error = measure_decision_latency(DecisionLatencyInput {
            observations: &[observation],
            policy: DecisionLatencyPolicy::DEFAULT_SAFE,
        })
        .unwrap_err();

        assert_eq!(error, DecisionLatencyError::ExecutionBlocked);
        assert!(error.discards_decision());
    }

    #[test]
    fn rejects_and_discards_delayed_decision_latency() {
        let observation = DecisionLatencyObservation {
            decision_time_ms: DecisionLatencyPolicy::DEFAULT_SAFE.max_decision_time_ms + 1,
            ..decision_latency_observation(DecisionLatencyScenario::LargeWindow)
        };

        let error = measure_decision_latency(DecisionLatencyInput {
            observations: &[observation],
            policy: DecisionLatencyPolicy::DEFAULT_SAFE,
        })
        .unwrap_err();

        assert_eq!(error, DecisionLatencyError::DecisionDelayedDiscarded);
        assert!(error.discards_decision());
        assert_eq!(
            error.action(),
            DecisionLatencyAction::DiscardDelayedDecision
        );
    }

    #[test]
    fn rejects_decision_latency_when_observation_set_is_empty() {
        let error = measure_decision_latency(DecisionLatencyInput {
            observations: &[],
            policy: DecisionLatencyPolicy::DEFAULT_SAFE,
        })
        .unwrap_err();

        assert_eq!(error, DecisionLatencyError::EmptyObservationSet);
    }

    #[test]
    fn rejects_decision_latency_when_policy_is_invalid() {
        let policy = DecisionLatencyPolicy {
            max_decision_time_ms: 0,
            ..DecisionLatencyPolicy::DEFAULT_SAFE
        };

        let error = measure_decision_latency(DecisionLatencyInput {
            observations: &[decision_latency_observation(
                DecisionLatencyScenario::LargeWindow,
            )],
            policy,
        })
        .unwrap_err();

        assert_eq!(error, DecisionLatencyError::InvalidPolicy);
    }
}
