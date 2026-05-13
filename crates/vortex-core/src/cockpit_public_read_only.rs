use chrono::DateTime;
use reqwest::blocking::Client;
use serde_json::Value;
use std::error::Error;
use std::fmt;
use std::fs;
use std::path::Path;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const BINANCE_TICKER_URL: &str = "https://api.binance.com/api/v3/ticker/price?symbol=BTCUSDT";
const BINANCE_ORDERBOOK_URL: &str = "https://api.binance.com/api/v3/depth?symbol=BTCUSDT&limit=5";
const GAMMA_EVENTS_DISCOVERY_URL: &str =
    "https://gamma-api.polymarket.com/events?active=true&closed=false&order=end_date&ascending=true&limit=20";
const GAMMA_EVENTS_BY_SLUG_URL: &str = "https://gamma-api.polymarket.com/events?slug=";
const CLOB_TIME_URL: &str = "https://clob.polymarket.com/time";
const CLOB_BOOK_URL: &str = "https://clob.polymarket.com/book?token_id=";
const BTC_UPDOWN_5M_SLUG_PREFIX: &str = "btc-updown-5m-";
const FIVE_MINUTES_SECONDS: i64 = 300;
pub const BEAT_TARGET_REMAINING_MS: i64 = 298_000;
pub const BEAT_CAPTURE_TOLERANCE_MS: i64 = 1_500;
const BINANCE_VISUAL_MOVE_THRESHOLD: f64 = 1.0;
const POLYMARKET_VISUAL_REACTION_THRESHOLD: f64 = 0.02;
const POLYMARKET_VISUAL_OVERREACTION_THRESHOLD: f64 = 0.10;
const MIN_PUBLIC_SERIES_METRIC_SAMPLES: usize = 3;
const BEAT_STATE_FILE: &str = "target/cockpit_public_read_only_beat_state.json";
const HTTP_TIMEOUT: Duration = Duration::from_secs(2);
const USER_AGENT: &str = "Poly-Vortex Cockpit PUBLIC_READ_ONLY";

#[derive(Debug, Clone, PartialEq)]
pub struct CockpitVisualSnapshot {
    pub created_at_unix_ms: u128,
    pub visual_state: VisualState,
    pub binance: BinanceVisualSnapshot,
    pub polymarket_time: SourceSnapshot<String>,
    pub market_discovery: MarketDiscoverySnapshot,
    pub orderbooks: Vec<PolymarketOrderbookSnapshot>,
    pub beat: BeatSnapshot,
    pub computed_metrics: ComputedMetricsSnapshot,
    pub blockers: BlockerStatusSnapshot,
    pub data_quality: DataQualitySnapshot,
    pub security: SecurityEvidence,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VisualState {
    PublicDataLive,
    PublicDataPartial,
    Degraded,
    BlockedSafe,
}

impl fmt::Display for VisualState {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let value = match self {
            Self::PublicDataLive => "PUBLIC_DATA_LIVE",
            Self::PublicDataPartial => "PUBLIC_DATA_PARTIAL",
            Self::Degraded => "DEGRADED",
            Self::BlockedSafe => "BLOCKED_SAFE",
        };

        formatter.write_str(value)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceStatus {
    Ok,
    InsufficientData,
    SourceUnavailable,
    Error,
    BlockedByPolicy,
}

impl fmt::Display for SourceStatus {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let value = match self {
            Self::Ok => "OK",
            Self::InsufficientData => "INSUFFICIENT_DATA",
            Self::SourceUnavailable => "SOURCE_UNAVAILABLE",
            Self::Error => "ERROR",
            Self::BlockedByPolicy => "BLOCKED_BY_POLICY",
        };

        formatter.write_str(value)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SourceSnapshot<T> {
    pub value: Option<T>,
    pub source_status: SourceStatus,
    pub latency_ms: Option<u128>,
    pub received_at_unix_ms: u128,
    pub data_age_ms: Option<u128>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BinanceVisualSnapshot {
    pub symbol: String,
    pub price: SourceSnapshot<String>,
    pub best_bid: Option<String>,
    pub best_ask: Option<String>,
    pub spread: Option<String>,
    pub orderbook_status: SourceStatus,
    pub orderbook_latency_ms: Option<u128>,
    pub orderbook_error: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MarketDiscoverySnapshot {
    pub result: MarketDiscoveryResult,
    pub current_market_title: Option<String>,
    pub current_slug: Option<String>,
    pub current_condition_id: Option<String>,
    pub current_token_ids: Vec<String>,
    pub current_outcomes: Vec<String>,
    pub current_close_or_resolution_time: Option<String>,
    pub current_time_remaining_ms: Option<i64>,
    pub next_market_title: Option<String>,
    pub next_slug: Option<String>,
    pub next_condition_id: Option<String>,
    pub next_token_ids: Vec<String>,
    pub next_outcomes: Vec<String>,
    pub next_close_or_resolution_time: Option<String>,
    pub confidence_score: u8,
    pub discovery_reason: String,
    pub candidates: Vec<MarketCandidateDiagnostic>,
    pub source_status: SourceStatus,
    pub latency_ms: Option<u128>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarketDiscoveryResult {
    MarketFoundConfident,
    MarketDiscoveryUncertain,
    MarketNotFound,
    SourceUnavailable,
}

impl fmt::Display for MarketDiscoveryResult {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let value = match self {
            Self::MarketFoundConfident => "MARKET_FOUND_CONFIDENT",
            Self::MarketDiscoveryUncertain => "MARKET_DISCOVERY_UNCERTAIN",
            Self::MarketNotFound => "MARKET_NOT_FOUND",
            Self::SourceUnavailable => "SOURCE_UNAVAILABLE",
        };

        formatter.write_str(value)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CandidateClassification {
    CurrentMarketConfirmed,
    NextMarketCandidate,
    MarketExpired,
    MarketDiscoveryUncertain,
    MarketNotFound,
    BlockedByPolicy,
}

impl fmt::Display for CandidateClassification {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let value = match self {
            Self::CurrentMarketConfirmed => "CURRENT_MARKET_CONFIRMED",
            Self::NextMarketCandidate => "NEXT_MARKET_CANDIDATE",
            Self::MarketExpired => "MARKET_EXPIRED",
            Self::MarketDiscoveryUncertain => "MARKET_DISCOVERY_UNCERTAIN",
            Self::MarketNotFound => "MARKET_NOT_FOUND",
            Self::BlockedByPolicy => "BLOCKED_BY_POLICY",
        };

        formatter.write_str(value)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MarketCandidateDiagnostic {
    pub event_slug: Option<String>,
    pub market_slug: Option<String>,
    pub title: Option<String>,
    pub start_date: Option<String>,
    pub end_date: Option<String>,
    pub seconds_remaining: Option<i64>,
    pub duration_minutes: Option<f64>,
    pub accepting_orders: Option<bool>,
    pub enable_order_book: Option<bool>,
    pub condition_id_present: bool,
    pub clob_token_ids_status: String,
    pub outcomes_status: String,
    pub score: u8,
    pub rejection_reason: String,
    pub classification: CandidateClassification,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PolymarketOrderbookSnapshot {
    pub token_id: String,
    pub outcome: String,
    pub market: Option<String>,
    pub best_bid: Option<String>,
    pub best_ask: Option<String>,
    pub spread: Option<String>,
    pub depth_bids: usize,
    pub depth_asks: usize,
    pub hash: Option<String>,
    pub book_timestamp: Option<String>,
    pub tick_size: Option<String>,
    pub min_order_size: Option<String>,
    pub last_trade_price: Option<String>,
    pub source_status: SourceStatus,
    pub latency_ms: Option<u128>,
    pub data_age_ms: Option<u128>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BeatStatus {
    BeatWaitingMarket,
    BeatWaitingWindow,
    BeatCaptured,
    BeatMissed,
    BeatExpired,
    BeatBlockedByPolicy,
    BeatInsufficientData,
}

impl fmt::Display for BeatStatus {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let value = match self {
            Self::BeatWaitingMarket => "BEAT_WAITING_MARKET",
            Self::BeatWaitingWindow => "BEAT_WAITING_WINDOW",
            Self::BeatCaptured => "BEAT_CAPTURED",
            Self::BeatMissed => "BEAT_MISSED",
            Self::BeatExpired => "BEAT_EXPIRED",
            Self::BeatBlockedByPolicy => "BEAT_BLOCKED_BY_POLICY",
            Self::BeatInsufficientData => "BEAT_INSUFFICIENT_DATA",
        };

        formatter.write_str(value)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BeatSnapshot {
    pub status: BeatStatus,
    pub reason: String,
    pub target_remaining_ms: i64,
    pub tolerance_ms: i64,
    pub beat_condition_id: Option<String>,
    pub beat_slug: Option<String>,
    pub beat_token_ids: Vec<String>,
    pub beat_captured_at_unix_ms: Option<u128>,
    pub beat_remaining_ms: Option<i64>,
    pub beat_binance_price: Option<String>,
    pub beat_polymarket_up_bid: Option<String>,
    pub beat_polymarket_up_ask: Option<String>,
    pub beat_polymarket_up_mid: Option<String>,
    pub beat_polymarket_down_bid: Option<String>,
    pub beat_polymarket_down_ask: Option<String>,
    pub beat_polymarket_down_mid: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComputedMetricsSnapshot {
    pub delta_binance_vs_polymarket: String,
    pub ofi: String,
    pub cvd: String,
    pub volatility_stddev: String,
    pub beat_reference: String,
    pub calculation_status: SourceStatus,
    pub calculation_reason: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PostBeatSeriesStatus {
    SeriesNotStarted,
    SeriesWaitingBeat,
    SeriesCollecting,
    SeriesPartialData,
    SeriesSourceUnavailable,
    SeriesExpiredByRollover,
    SeriesCompleted,
    SeriesBlockedByPolicy,
}

impl fmt::Display for PostBeatSeriesStatus {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let value = match self {
            Self::SeriesNotStarted => "SERIES_NOT_STARTED",
            Self::SeriesWaitingBeat => "SERIES_WAITING_BEAT",
            Self::SeriesCollecting => "SERIES_COLLECTING",
            Self::SeriesPartialData => "SERIES_PARTIAL_DATA",
            Self::SeriesSourceUnavailable => "SERIES_SOURCE_UNAVAILABLE",
            Self::SeriesExpiredByRollover => "SERIES_EXPIRED_BY_ROLLOVER",
            Self::SeriesCompleted => "SERIES_COMPLETED",
            Self::SeriesBlockedByPolicy => "SERIES_BLOCKED_BY_POLICY",
        };

        formatter.write_str(value)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PostBeatSampleStatus {
    SampleOk,
    SamplePartialData,
    SampleSourceUnavailable,
    SampleBlockedByPolicy,
}

impl fmt::Display for PostBeatSampleStatus {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let value = match self {
            Self::SampleOk => "SAMPLE_OK",
            Self::SamplePartialData => "SAMPLE_PARTIAL_DATA",
            Self::SampleSourceUnavailable => "SAMPLE_SOURCE_UNAVAILABLE",
            Self::SampleBlockedByPolicy => "SAMPLE_BLOCKED_BY_POLICY",
        };

        formatter.write_str(value)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinanceMoveDirection {
    Up,
    Down,
    Flat,
    InsufficientData,
}

impl fmt::Display for BinanceMoveDirection {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let value = match self {
            Self::Up => "UP",
            Self::Down => "DOWN",
            Self::Flat => "FLAT",
            Self::InsufficientData => "INSUFFICIENT_DATA",
        };

        formatter.write_str(value)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PolymarketReactionDirection {
    UpRepriced,
    DownRepriced,
    Mixed,
    Flat,
    InsufficientData,
}

impl fmt::Display for PolymarketReactionDirection {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let value = match self {
            Self::UpRepriced => "UP_REPRICED",
            Self::DownRepriced => "DOWN_REPRICED",
            Self::Mixed => "MIXED",
            Self::Flat => "FLAT",
            Self::InsufficientData => "INSUFFICIENT_DATA",
        };

        formatter.write_str(value)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ObservationalDivergenceStatus {
    Aligned,
    BinanceMovedPolyLagging,
    PolyMovedWithoutBinance,
    PolyOverreacted,
    MixedOrNoisy,
    InsufficientData,
}

impl fmt::Display for ObservationalDivergenceStatus {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let value = match self {
            Self::Aligned => "ALIGNED",
            Self::BinanceMovedPolyLagging => "BINANCE_MOVED_POLY_LAGGING",
            Self::PolyMovedWithoutBinance => "POLY_MOVED_WITHOUT_BINANCE",
            Self::PolyOverreacted => "POLY_OVERREACTED",
            Self::MixedOrNoisy => "MIXED_OR_NOISY",
            Self::InsufficientData => "INSUFFICIENT_DATA",
        };

        formatter.write_str(value)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PostBeatSample {
    pub sample_index: u64,
    pub slug: String,
    pub condition_id: String,
    pub up_token_id: String,
    pub down_token_id: String,
    pub outcomes: Vec<String>,
    pub captured_at_unix_ms: u128,
    pub remaining_ms: Option<i64>,
    pub binance_price: Option<String>,
    pub binance_delta_from_beat: Option<String>,
    pub binance_direction_from_beat: BinanceMoveDirection,
    pub up_bid: Option<String>,
    pub up_ask: Option<String>,
    pub up_mid: Option<String>,
    pub up_delta_from_beat: Option<String>,
    pub up_depth_bids: usize,
    pub up_depth_asks: usize,
    pub down_bid: Option<String>,
    pub down_ask: Option<String>,
    pub down_mid: Option<String>,
    pub down_delta_from_beat: Option<String>,
    pub down_depth_bids: usize,
    pub down_depth_asks: usize,
    pub polymarket_reaction_direction: PolymarketReactionDirection,
    pub binance_move_abs: Option<String>,
    pub polymarket_up_move_abs: Option<String>,
    pub polymarket_down_move_abs: Option<String>,
    pub divergence_status: ObservationalDivergenceStatus,
    pub divergence_reason: String,
    pub polymarket_btc_reference_price: Option<String>,
    pub polymarket_btc_reference_status: String,
    pub binance_latency_ms: Option<u128>,
    pub polymarket_book_latency_ms: Option<u128>,
    pub source_status: SourceStatus,
    pub sample_status: PostBeatSampleStatus,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PostBeatSeriesSummary {
    pub samples_count: usize,
    pub partial_samples_count: usize,
    pub source_unavailable_samples_count: usize,
    pub first_binance_delta: Option<String>,
    pub last_binance_delta: Option<String>,
    pub max_binance_delta: Option<String>,
    pub min_binance_delta: Option<String>,
    pub first_up_delta: Option<String>,
    pub last_up_delta: Option<String>,
    pub first_down_delta: Option<String>,
    pub last_down_delta: Option<String>,
    pub last_binance_direction: Option<BinanceMoveDirection>,
    pub last_polymarket_reaction_direction: Option<PolymarketReactionDirection>,
    pub last_divergence_status: Option<ObservationalDivergenceStatus>,
    pub last_divergence_reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PublicSeriesMetrics {
    pub sample_count: usize,
    pub binance_delta_last: Option<String>,
    pub binance_delta_max: Option<String>,
    pub binance_delta_min: Option<String>,
    pub binance_volatility_stddev: Option<String>,
    pub binance_direction_bias: String,
    pub binance_accumulated_move: Option<String>,
    pub binance_largest_move: Option<String>,
    pub binance_smallest_move: Option<String>,
    pub binance_velocity_per_second: Option<String>,
    pub up_delta_last: Option<String>,
    pub down_delta_last: Option<String>,
    pub up_reaction_strength: Option<String>,
    pub down_reaction_strength: Option<String>,
    pub up_reaction_velocity_per_second: Option<String>,
    pub down_reaction_velocity_per_second: Option<String>,
    pub polymarket_reaction_direction: PolymarketReactionDirection,
    pub reaction_quality: String,
    pub visual_lag_status: String,
    pub divergence_status: ObservationalDivergenceStatus,
    pub divergence_reason: String,
    pub ofi_status: String,
    pub ofi_value: Option<String>,
    pub cvd_status: String,
    pub cvd_value: Option<String>,
    pub metrics_status: SourceStatus,
    pub metrics_reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockerStatusSnapshot {
    pub auth_blocker_001_active: bool,
    pub blocker_001_active: bool,
    pub clob_private_blocked: bool,
    pub data_orders_blocked: bool,
    pub authenticated_trades_blocked: bool,
    pub user_channel_authenticated_blocked: bool,
    pub private_key_blocked: bool,
    pub clob_l2_real_blocked: bool,
    pub real_order_blocked: bool,
    pub real_cancel_blocked: bool,
    pub relayer_submit_blocked: bool,
    pub live_trading_blocked: bool,
}

impl BlockerStatusSnapshot {
    pub const fn active() -> Self {
        Self {
            auth_blocker_001_active: true,
            blocker_001_active: true,
            clob_private_blocked: true,
            data_orders_blocked: true,
            authenticated_trades_blocked: true,
            user_channel_authenticated_blocked: true,
            private_key_blocked: true,
            clob_l2_real_blocked: true,
            real_order_blocked: true,
            real_cancel_blocked: true,
            relayer_submit_blocked: true,
            live_trading_blocked: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataQualitySnapshot {
    pub is_public_read_only: bool,
    pub is_tradable: bool,
    pub can_send_orders: bool,
    pub can_cancel_orders: bool,
    pub private_data_used: bool,
    pub credentials_used: bool,
    pub private_or_mutable_call_used: bool,
}

impl DataQualitySnapshot {
    pub const fn public_read_only() -> Self {
        Self {
            is_public_read_only: true,
            is_tradable: false,
            can_send_orders: false,
            can_cancel_orders: false,
            private_data_used: false,
            credentials_used: false,
            private_or_mutable_call_used: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SecurityEvidence {
    pub env_read: bool,
    pub credentials_used: bool,
    pub private_key_used: bool,
    pub authenticated_header_used: bool,
    pub private_endpoint_called: bool,
    pub mutable_endpoint_called: bool,
    pub endpoints_called: Vec<String>,
}

#[derive(Debug)]
pub enum CockpitError {
    HttpClient(String),
}

impl fmt::Display for CockpitError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::HttpClient(message) => write!(formatter, "cliente HTTP invalido: {message}"),
        }
    }
}

impl Error for CockpitError {}

#[derive(Debug)]
struct TimedJson {
    value: Value,
    latency_ms: u128,
    received_at_unix_ms: u128,
}

#[derive(Debug)]
struct PublicHttpClient {
    client: Client,
    endpoints_called: Vec<String>,
}

impl PublicHttpClient {
    fn new() -> Result<Self, CockpitError> {
        let client = Client::builder()
            .timeout(HTTP_TIMEOUT)
            .user_agent(USER_AGENT)
            .build()
            .map_err(|error| CockpitError::HttpClient(error.to_string()))?;

        Ok(Self {
            client,
            endpoints_called: Vec::new(),
        })
    }

    fn get_json(&mut self, url: &str) -> Result<TimedJson, String> {
        if !is_allowed_public_get_url(url) {
            return Err(format!("endpoint bloqueado por politica: {url}"));
        }

        self.endpoints_called.push(redact_url_for_evidence(url));
        let started = Instant::now();
        let response = self
            .client
            .get(url)
            .send()
            .map_err(|error| error.to_string())?;
        let latency_ms = started.elapsed().as_millis();
        let received_at_unix_ms = unix_ms_now();

        if !response.status().is_success() {
            return Err(format!("HTTP {}", response.status()));
        }

        response
            .json::<Value>()
            .map(|value| TimedJson {
                value,
                latency_ms,
                received_at_unix_ms,
            })
            .map_err(|error| error.to_string())
    }
}

pub fn run_cockpit_once() -> Result<CockpitVisualSnapshot, CockpitError> {
    let mut client = PublicHttpClient::new()?;

    let binance = collect_binance_snapshot(&mut client);
    let polymarket_time = collect_clob_time(&mut client);
    let market_discovery =
        discover_btc_up_down_market(&mut client, polymarket_time.value.as_deref());

    let orderbooks = if market_discovery.result == MarketDiscoveryResult::MarketFoundConfident {
        collect_polymarket_orderbooks(&mut client, &market_discovery)
    } else {
        Vec::new()
    };

    let beat = evaluate_beat_state(&binance, &market_discovery, &orderbooks);
    let computed_metrics = compute_metrics(&binance, &market_discovery, &beat);
    let visual_state = visual_state(&binance, &market_discovery, &orderbooks);
    let security = SecurityEvidence {
        env_read: false,
        credentials_used: false,
        private_key_used: false,
        authenticated_header_used: false,
        private_endpoint_called: false,
        mutable_endpoint_called: false,
        endpoints_called: client.endpoints_called,
    };

    Ok(CockpitVisualSnapshot {
        created_at_unix_ms: unix_ms_now(),
        visual_state,
        binance,
        polymarket_time,
        market_discovery,
        orderbooks,
        beat,
        computed_metrics,
        blockers: BlockerStatusSnapshot::active(),
        data_quality: DataQualitySnapshot::public_read_only(),
        security,
    })
}

fn collect_binance_snapshot(client: &mut PublicHttpClient) -> BinanceVisualSnapshot {
    let price = match client.get_json(BINANCE_TICKER_URL) {
        Ok(response) => {
            let price = response
                .value
                .get("price")
                .and_then(Value::as_str)
                .map(str::to_string);
            source_snapshot_from_value(price, response)
        }
        Err(error) => SourceSnapshot {
            value: None,
            source_status: SourceStatus::SourceUnavailable,
            latency_ms: None,
            received_at_unix_ms: unix_ms_now(),
            data_age_ms: None,
            error: Some(error),
        },
    };

    let mut best_bid = None;
    let mut best_ask = None;
    let mut spread = None;
    let mut orderbook_status = SourceStatus::SourceUnavailable;
    let mut orderbook_latency_ms = None;
    let mut orderbook_error = None;

    match client.get_json(BINANCE_ORDERBOOK_URL) {
        Ok(response) => {
            orderbook_latency_ms = Some(response.latency_ms);
            best_bid = first_level_value(&response.value, "bids");
            best_ask = first_level_value(&response.value, "asks");
            spread = decimal_spread(best_bid.as_deref(), best_ask.as_deref());
            orderbook_status = if best_bid.is_some() && best_ask.is_some() {
                SourceStatus::Ok
            } else {
                SourceStatus::InsufficientData
            };
        }
        Err(error) => {
            orderbook_error = Some(error);
        }
    }

    BinanceVisualSnapshot {
        symbol: "BTCUSDT".to_string(),
        price,
        best_bid,
        best_ask,
        spread,
        orderbook_status,
        orderbook_latency_ms,
        orderbook_error,
    }
}

fn collect_clob_time(client: &mut PublicHttpClient) -> SourceSnapshot<String> {
    match client.get_json(CLOB_TIME_URL) {
        Ok(response) => {
            let value = match &response.value {
                Value::Number(number) => Some(number.to_string()),
                Value::String(text) => Some(text.clone()),
                _ => None,
            };
            source_snapshot_from_value(value, response)
        }
        Err(error) => SourceSnapshot {
            value: None,
            source_status: SourceStatus::SourceUnavailable,
            latency_ms: None,
            received_at_unix_ms: unix_ms_now(),
            data_age_ms: None,
            error: Some(error),
        },
    }
}

fn discover_btc_up_down_market(
    client: &mut PublicHttpClient,
    clob_time_seconds: Option<&str>,
) -> MarketDiscoverySnapshot {
    let now_seconds = clob_time_seconds
        .and_then(|value| value.parse::<i64>().ok())
        .unwrap_or_else(unix_seconds_now);
    let now_ms = i128::from(now_seconds) * 1000;
    let mut candidates = Vec::new();
    let mut latency_ms = 0u128;
    let mut errors = Vec::new();

    for url in btc_updown_slug_urls(now_seconds) {
        match client.get_json(&url) {
            Ok(response) => {
                latency_ms = latency_ms.saturating_add(response.latency_ms);
                collect_events_response_candidates(&response.value, &mut candidates, now_ms);
            }
            Err(error) => errors.push(format!("slug lookup falhou: {error}")),
        }
    }

    match client.get_json(GAMMA_EVENTS_DISCOVERY_URL) {
        Ok(response) => {
            latency_ms = latency_ms.saturating_add(response.latency_ms);
            collect_events_response_candidates(&response.value, &mut candidates, now_ms);
        }
        Err(error) => errors.push(format!("fallback /events falhou: {error}")),
    }

    if candidates.is_empty() && !errors.is_empty() {
        return MarketDiscoverySnapshot {
            result: MarketDiscoveryResult::SourceUnavailable,
            current_market_title: None,
            current_slug: None,
            current_condition_id: None,
            current_token_ids: Vec::new(),
            current_outcomes: Vec::new(),
            current_close_or_resolution_time: None,
            current_time_remaining_ms: None,
            next_market_title: None,
            next_slug: None,
            next_condition_id: None,
            next_token_ids: Vec::new(),
            next_outcomes: Vec::new(),
            next_close_or_resolution_time: None,
            confidence_score: 0,
            discovery_reason:
                "Gamma /events public API indisponivel para slugs temporais e fallback".to_string(),
            candidates: vec![empty_candidate_diagnostic(
                CandidateClassification::BlockedByPolicy,
                &errors.join("; "),
            )],
            source_status: SourceStatus::SourceUnavailable,
            latency_ms: None,
            error: Some(errors.join("; ")),
        };
    }

    build_market_discovery_snapshot(candidates, latency_ms, errors)
}

fn collect_polymarket_orderbooks(
    client: &mut PublicHttpClient,
    discovery: &MarketDiscoverySnapshot,
) -> Vec<PolymarketOrderbookSnapshot> {
    discovery
        .current_token_ids
        .iter()
        .enumerate()
        .map(|(index, token_id)| {
            let outcome = discovery
                .current_outcomes
                .get(index)
                .cloned()
                .unwrap_or_else(|| format!("OUTCOME_{}", index + 1));
            collect_single_orderbook(client, token_id, outcome)
        })
        .collect()
}

fn collect_single_orderbook(
    client: &mut PublicHttpClient,
    token_id: &str,
    outcome: String,
) -> PolymarketOrderbookSnapshot {
    let url = format!("{CLOB_BOOK_URL}{token_id}");
    match client.get_json(&url) {
        Ok(response) => {
            let bids = response
                .value
                .get("bids")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            let asks = response
                .value
                .get("asks")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            let best_bid = best_book_price(&bids, BookSide::Bid);
            let best_ask = best_book_price(&asks, BookSide::Ask);
            let spread = decimal_spread(best_bid.as_deref(), best_ask.as_deref());
            let book_timestamp = json_string(&response.value, "timestamp");
            let data_age_ms = book_timestamp
                .as_deref()
                .and_then(parse_unix_timestamp_to_age_ms);

            PolymarketOrderbookSnapshot {
                token_id: token_id.to_string(),
                outcome,
                market: json_string(&response.value, "market"),
                best_bid,
                best_ask,
                spread,
                depth_bids: bids.len(),
                depth_asks: asks.len(),
                hash: json_string(&response.value, "hash"),
                book_timestamp,
                tick_size: json_string(&response.value, "tick_size"),
                min_order_size: json_string(&response.value, "min_order_size"),
                last_trade_price: json_string(&response.value, "last_trade_price"),
                source_status: SourceStatus::Ok,
                latency_ms: Some(response.latency_ms),
                data_age_ms,
                error: None,
            }
        }
        Err(error) => PolymarketOrderbookSnapshot {
            token_id: token_id.to_string(),
            outcome,
            market: None,
            best_bid: None,
            best_ask: None,
            spread: None,
            depth_bids: 0,
            depth_asks: 0,
            hash: None,
            book_timestamp: None,
            tick_size: None,
            min_order_size: None,
            last_trade_price: None,
            source_status: SourceStatus::SourceUnavailable,
            latency_ms: None,
            data_age_ms: None,
            error: Some(error),
        },
    }
}

fn evaluate_beat_state(
    binance: &BinanceVisualSnapshot,
    discovery: &MarketDiscoverySnapshot,
    orderbooks: &[PolymarketOrderbookSnapshot],
) -> BeatSnapshot {
    let Some(condition_id) = discovery.current_condition_id.clone() else {
        return beat_snapshot(
            BeatStatus::BeatWaitingMarket,
            "aguardando mercado confirmado com confidence_score >= 98",
            discovery,
        );
    };

    if discovery.result != MarketDiscoveryResult::MarketFoundConfident
        || discovery.confidence_score < 98
    {
        return beat_snapshot(
            BeatStatus::BeatWaitingMarket,
            "market_discovery.result diferente de MARKET_FOUND_CONFIDENT",
            discovery,
        );
    }

    if discovery.current_token_ids.len() != 2 {
        return beat_snapshot(
            BeatStatus::BeatBlockedByPolicy,
            "token_ids do mercado confirmado ausentes ou incompletos",
            discovery,
        );
    }

    if let Some(persisted) = load_persisted_beat() {
        if persisted.status == BeatStatus::BeatCaptured
            && persisted.beat_condition_id.as_deref() == Some(condition_id.as_str())
            && persisted.beat_slug == discovery.current_slug
            && persisted.beat_token_ids == discovery.current_token_ids
        {
            return persisted;
        }

        if persisted.status == BeatStatus::BeatCaptured {
            let mut expired = persisted;
            expired.status = BeatStatus::BeatExpired;
            expired.reason =
                "beat expirado por rollover; condition_id, slug ou token_ids mudaram".to_string();
            let _ = save_beat_state(&expired);
        }
    }

    let Some(remaining_ms) = discovery.current_time_remaining_ms else {
        return beat_snapshot(
            BeatStatus::BeatInsufficientData,
            "tempo restante do mercado indisponivel para janela 4:58",
            discovery,
        );
    };

    match classify_beat_window(remaining_ms) {
        BeatWindowPosition::Waiting => beat_snapshot(
            BeatStatus::BeatWaitingWindow,
            "mercado confirmado; aguardando marco regressivo 4:58",
            discovery,
        ),
        BeatWindowPosition::Missed => {
            let beat = beat_snapshot(
                BeatStatus::BeatMissed,
                "beat perdido neste mercado; aguardando proximo mercado",
                discovery,
            );
            let _ = save_beat_state(&beat);
            beat
        }
        BeatWindowPosition::Capture => {
            capture_beat_snapshot(binance, discovery, orderbooks, remaining_ms)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BeatWindowPosition {
    Waiting,
    Capture,
    Missed,
}

fn classify_beat_window(remaining_ms: i64) -> BeatWindowPosition {
    let minimum = BEAT_TARGET_REMAINING_MS - BEAT_CAPTURE_TOLERANCE_MS;
    let maximum = BEAT_TARGET_REMAINING_MS + BEAT_CAPTURE_TOLERANCE_MS;

    if remaining_ms > maximum {
        BeatWindowPosition::Waiting
    } else if remaining_ms < minimum {
        BeatWindowPosition::Missed
    } else {
        BeatWindowPosition::Capture
    }
}

fn capture_beat_snapshot(
    binance: &BinanceVisualSnapshot,
    discovery: &MarketDiscoverySnapshot,
    orderbooks: &[PolymarketOrderbookSnapshot],
    remaining_ms: i64,
) -> BeatSnapshot {
    let Some(binance_price) = binance.price.value.clone() else {
        return beat_snapshot(
            BeatStatus::BeatInsufficientData,
            "faltou preco Binance no momento de captura 4:58",
            discovery,
        );
    };

    let Some(up_book) = find_orderbook_by_outcome(orderbooks, "up") else {
        return beat_snapshot(
            BeatStatus::BeatInsufficientData,
            "faltou orderbook Polymarket Up no momento de captura 4:58",
            discovery,
        );
    };
    let Some(down_book) = find_orderbook_by_outcome(orderbooks, "down") else {
        return beat_snapshot(
            BeatStatus::BeatInsufficientData,
            "faltou orderbook Polymarket Down no momento de captura 4:58",
            discovery,
        );
    };

    if up_book.source_status != SourceStatus::Ok || down_book.source_status != SourceStatus::Ok {
        return beat_snapshot(
            BeatStatus::BeatInsufficientData,
            "orderbook Polymarket publico nao estava OK no momento de captura 4:58",
            discovery,
        );
    }

    let beat = BeatSnapshot {
        status: BeatStatus::BeatCaptured,
        reason: "beat capturado dentro da janela valida do marco regressivo 4:58".to_string(),
        target_remaining_ms: BEAT_TARGET_REMAINING_MS,
        tolerance_ms: BEAT_CAPTURE_TOLERANCE_MS,
        beat_condition_id: discovery.current_condition_id.clone(),
        beat_slug: discovery.current_slug.clone(),
        beat_token_ids: discovery.current_token_ids.clone(),
        beat_captured_at_unix_ms: Some(unix_ms_now()),
        beat_remaining_ms: Some(remaining_ms),
        beat_binance_price: Some(binance_price),
        beat_polymarket_up_bid: up_book.best_bid.clone(),
        beat_polymarket_up_ask: up_book.best_ask.clone(),
        beat_polymarket_up_mid: decimal_mid(
            up_book.best_bid.as_deref(),
            up_book.best_ask.as_deref(),
        ),
        beat_polymarket_down_bid: down_book.best_bid.clone(),
        beat_polymarket_down_ask: down_book.best_ask.clone(),
        beat_polymarket_down_mid: decimal_mid(
            down_book.best_bid.as_deref(),
            down_book.best_ask.as_deref(),
        ),
    };

    let _ = save_beat_state(&beat);
    beat
}

fn beat_snapshot(
    status: BeatStatus,
    reason: &str,
    discovery: &MarketDiscoverySnapshot,
) -> BeatSnapshot {
    BeatSnapshot {
        status,
        reason: reason.to_string(),
        target_remaining_ms: BEAT_TARGET_REMAINING_MS,
        tolerance_ms: BEAT_CAPTURE_TOLERANCE_MS,
        beat_condition_id: discovery.current_condition_id.clone(),
        beat_slug: discovery.current_slug.clone(),
        beat_token_ids: discovery.current_token_ids.clone(),
        beat_captured_at_unix_ms: None,
        beat_remaining_ms: discovery.current_time_remaining_ms,
        beat_binance_price: None,
        beat_polymarket_up_bid: None,
        beat_polymarket_up_ask: None,
        beat_polymarket_up_mid: None,
        beat_polymarket_down_bid: None,
        beat_polymarket_down_ask: None,
        beat_polymarket_down_mid: None,
    }
}

fn find_orderbook_by_outcome<'a>(
    orderbooks: &'a [PolymarketOrderbookSnapshot],
    expected: &str,
) -> Option<&'a PolymarketOrderbookSnapshot> {
    orderbooks
        .iter()
        .find(|book| book.outcome.to_ascii_lowercase().contains(expected))
}

fn load_persisted_beat() -> Option<BeatSnapshot> {
    let text = fs::read_to_string(BEAT_STATE_FILE).ok()?;
    let value = serde_json::from_str::<Value>(&text).ok()?;
    Some(BeatSnapshot {
        status: beat_status_from_str(value.get("status")?.as_str()?)?,
        reason: json_string(&value, "reason").unwrap_or_default(),
        target_remaining_ms: value
            .get("target_remaining_ms")
            .and_then(Value::as_i64)
            .unwrap_or(BEAT_TARGET_REMAINING_MS),
        tolerance_ms: value
            .get("tolerance_ms")
            .and_then(Value::as_i64)
            .unwrap_or(BEAT_CAPTURE_TOLERANCE_MS),
        beat_condition_id: json_string(&value, "beat_condition_id"),
        beat_slug: json_string(&value, "beat_slug"),
        beat_token_ids: parse_string_list_field_detailed(&value, &["beat_token_ids"]).values,
        beat_captured_at_unix_ms: value
            .get("beat_captured_at_unix_ms")
            .and_then(Value::as_u64)
            .map(u128::from),
        beat_remaining_ms: value.get("beat_remaining_ms").and_then(Value::as_i64),
        beat_binance_price: json_string(&value, "beat_binance_price"),
        beat_polymarket_up_bid: json_string(&value, "beat_polymarket_up_bid"),
        beat_polymarket_up_ask: json_string(&value, "beat_polymarket_up_ask"),
        beat_polymarket_up_mid: json_string(&value, "beat_polymarket_up_mid"),
        beat_polymarket_down_bid: json_string(&value, "beat_polymarket_down_bid"),
        beat_polymarket_down_ask: json_string(&value, "beat_polymarket_down_ask"),
        beat_polymarket_down_mid: json_string(&value, "beat_polymarket_down_mid"),
    })
}

fn save_beat_state(beat: &BeatSnapshot) -> Result<(), String> {
    if let Some(parent) = Path::new(BEAT_STATE_FILE).parent() {
        fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }

    let value = serde_json::json!({
        "status": beat.status.to_string(),
        "reason": &beat.reason,
        "target_remaining_ms": beat.target_remaining_ms,
        "tolerance_ms": beat.tolerance_ms,
        "beat_condition_id": &beat.beat_condition_id,
        "beat_slug": &beat.beat_slug,
        "beat_token_ids": &beat.beat_token_ids,
        "beat_captured_at_unix_ms": beat.beat_captured_at_unix_ms,
        "beat_remaining_ms": beat.beat_remaining_ms,
        "beat_binance_price": &beat.beat_binance_price,
        "beat_polymarket_up_bid": &beat.beat_polymarket_up_bid,
        "beat_polymarket_up_ask": &beat.beat_polymarket_up_ask,
        "beat_polymarket_up_mid": &beat.beat_polymarket_up_mid,
        "beat_polymarket_down_bid": &beat.beat_polymarket_down_bid,
        "beat_polymarket_down_ask": &beat.beat_polymarket_down_ask,
        "beat_polymarket_down_mid": &beat.beat_polymarket_down_mid,
    });
    let text = serde_json::to_string_pretty(&value).map_err(|error| error.to_string())?;
    fs::write(BEAT_STATE_FILE, text).map_err(|error| error.to_string())
}

fn beat_status_from_str(value: &str) -> Option<BeatStatus> {
    match value {
        "BEAT_WAITING_MARKET" => Some(BeatStatus::BeatWaitingMarket),
        "BEAT_WAITING_WINDOW" => Some(BeatStatus::BeatWaitingWindow),
        "BEAT_CAPTURED" => Some(BeatStatus::BeatCaptured),
        "BEAT_MISSED" => Some(BeatStatus::BeatMissed),
        "BEAT_EXPIRED" => Some(BeatStatus::BeatExpired),
        "BEAT_BLOCKED_BY_POLICY" => Some(BeatStatus::BeatBlockedByPolicy),
        "BEAT_INSUFFICIENT_DATA" => Some(BeatStatus::BeatInsufficientData),
        _ => None,
    }
}

fn compute_metrics(
    binance: &BinanceVisualSnapshot,
    discovery: &MarketDiscoverySnapshot,
    beat: &BeatSnapshot,
) -> ComputedMetricsSnapshot {
    let Some(binance_price) = binance.price.value.as_deref().and_then(parse_decimal) else {
        return unavailable_metrics("preco Binance indisponivel");
    };

    if discovery.result != MarketDiscoveryResult::MarketFoundConfident {
        return unavailable_metrics("mercado Polymarket nao confirmado com confianca >= 98%");
    }

    if beat.status != BeatStatus::BeatCaptured {
        return unavailable_metrics(&format!(
            "BLOCKED_BY_BEAT_NOT_CAPTURED: delta operacional bloqueado; beat_status={} ({})",
            beat.status, beat.reason
        ));
    }

    let Some(beat_price) = beat.beat_binance_price.as_deref().and_then(parse_decimal) else {
        return unavailable_metrics("beat Binance indisponivel ou invalido");
    };

    let delta = binance_price - beat_price;

    ComputedMetricsSnapshot {
        delta_binance_vs_polymarket: format!("{delta:.4}"),
        ofi: "INSUFFICIENT_DATA: requer serie temporal de book".to_string(),
        cvd: "INSUFFICIENT_DATA: requer fluxo de trades publico/serie temporal".to_string(),
        volatility_stddev: "INSUFFICIENT_DATA: requer janela historica".to_string(),
        beat_reference: beat
            .beat_condition_id
            .clone()
            .unwrap_or_else(|| "INSUFFICIENT_DATA".to_string()),
        calculation_status: SourceStatus::InsufficientData,
        calculation_reason: "movimento Binance calculado a partir do beat publico 4:58; reacao Polymarket e divergencia sao observacionais e exigem serie temporal/calibracao"
            .to_string(),
    }
}

pub fn build_post_beat_sample(
    sample_index: u64,
    snapshot: &CockpitVisualSnapshot,
) -> PostBeatSample {
    let slug = snapshot
        .market_discovery
        .current_slug
        .clone()
        .unwrap_or_else(|| "INDISPONIVEL".to_string());
    let condition_id = snapshot
        .market_discovery
        .current_condition_id
        .clone()
        .unwrap_or_else(|| "INDISPONIVEL".to_string());
    let up_token_id = snapshot
        .market_discovery
        .current_token_ids
        .first()
        .cloned()
        .unwrap_or_else(|| "INDISPONIVEL".to_string());
    let down_token_id = snapshot
        .market_discovery
        .current_token_ids
        .get(1)
        .cloned()
        .unwrap_or_else(|| "INDISPONIVEL".to_string());
    let up_book = find_orderbook_by_outcome(&snapshot.orderbooks, "up");
    let down_book = find_orderbook_by_outcome(&snapshot.orderbooks, "down");
    let up_mid =
        up_book.and_then(|book| decimal_mid(book.best_bid.as_deref(), book.best_ask.as_deref()));
    let down_mid =
        down_book.and_then(|book| decimal_mid(book.best_bid.as_deref(), book.best_ask.as_deref()));
    let binance_delta = decimal_delta(
        snapshot.binance.price.value.as_deref(),
        snapshot.beat.beat_binance_price.as_deref(),
    );
    let up_delta = decimal_delta(
        up_mid.as_deref(),
        snapshot.beat.beat_polymarket_up_mid.as_deref(),
    );
    let down_delta = decimal_delta(
        down_mid.as_deref(),
        snapshot.beat.beat_polymarket_down_mid.as_deref(),
    );
    let binance_direction_from_beat = binance_direction_from_delta(binance_delta.as_deref());
    let polymarket_reaction_direction =
        polymarket_reaction_from_deltas(up_delta.as_deref(), down_delta.as_deref());
    let (divergence_status, divergence_reason) = classify_observational_divergence(
        binance_direction_from_beat,
        polymarket_reaction_direction,
        decimal_abs(binance_delta.as_deref()).as_deref(),
        decimal_abs(up_delta.as_deref()).as_deref(),
        decimal_abs(down_delta.as_deref()).as_deref(),
    );
    let polymarket_book_latency_ms = snapshot
        .orderbooks
        .iter()
        .filter_map(|book| book.latency_ms)
        .max();
    let source_status = post_beat_source_status(snapshot, up_book, down_book);
    let sample_status = post_beat_sample_status(
        snapshot,
        source_status,
        &binance_delta,
        &up_delta,
        &down_delta,
    );

    PostBeatSample {
        sample_index,
        slug,
        condition_id,
        up_token_id,
        down_token_id,
        outcomes: snapshot.market_discovery.current_outcomes.clone(),
        captured_at_unix_ms: snapshot.created_at_unix_ms,
        remaining_ms: snapshot.market_discovery.current_time_remaining_ms,
        binance_price: snapshot.binance.price.value.clone(),
        binance_move_abs: decimal_abs(binance_delta.as_deref()),
        binance_delta_from_beat: binance_delta,
        binance_direction_from_beat,
        up_bid: up_book.and_then(|book| book.best_bid.clone()),
        up_ask: up_book.and_then(|book| book.best_ask.clone()),
        up_mid,
        polymarket_up_move_abs: decimal_abs(up_delta.as_deref()),
        up_delta_from_beat: up_delta,
        up_depth_bids: up_book.map(|book| book.depth_bids).unwrap_or_default(),
        up_depth_asks: up_book.map(|book| book.depth_asks).unwrap_or_default(),
        down_bid: down_book.and_then(|book| book.best_bid.clone()),
        down_ask: down_book.and_then(|book| book.best_ask.clone()),
        down_mid,
        polymarket_down_move_abs: decimal_abs(down_delta.as_deref()),
        down_delta_from_beat: down_delta,
        down_depth_bids: down_book.map(|book| book.depth_bids).unwrap_or_default(),
        down_depth_asks: down_book.map(|book| book.depth_asks).unwrap_or_default(),
        polymarket_reaction_direction,
        divergence_status,
        divergence_reason,
        polymarket_btc_reference_price: None,
        polymarket_btc_reference_status: "NOT_PUBLICLY_AVAILABLE".to_string(),
        binance_latency_ms: snapshot.binance.price.latency_ms,
        polymarket_book_latency_ms,
        source_status,
        sample_status,
    }
}

pub fn summarize_post_beat_series(samples: &[PostBeatSample]) -> PostBeatSeriesSummary {
    PostBeatSeriesSummary {
        samples_count: samples.len(),
        partial_samples_count: samples
            .iter()
            .filter(|sample| sample.sample_status == PostBeatSampleStatus::SamplePartialData)
            .count(),
        source_unavailable_samples_count: samples
            .iter()
            .filter(|sample| sample.sample_status == PostBeatSampleStatus::SampleSourceUnavailable)
            .count(),
        first_binance_delta: first_value(samples, |sample| {
            sample.binance_delta_from_beat.as_deref()
        }),
        last_binance_delta: last_value(samples, |sample| sample.binance_delta_from_beat.as_deref()),
        max_binance_delta: extreme_decimal(
            samples,
            |sample| sample.binance_delta_from_beat.as_deref(),
            DecimalExtreme::Max,
        ),
        min_binance_delta: extreme_decimal(
            samples,
            |sample| sample.binance_delta_from_beat.as_deref(),
            DecimalExtreme::Min,
        ),
        first_up_delta: first_value(samples, |sample| sample.up_delta_from_beat.as_deref()),
        last_up_delta: last_value(samples, |sample| sample.up_delta_from_beat.as_deref()),
        first_down_delta: first_value(samples, |sample| sample.down_delta_from_beat.as_deref()),
        last_down_delta: last_value(samples, |sample| sample.down_delta_from_beat.as_deref()),
        last_binance_direction: samples
            .last()
            .map(|sample| sample.binance_direction_from_beat),
        last_polymarket_reaction_direction: samples
            .last()
            .map(|sample| sample.polymarket_reaction_direction),
        last_divergence_status: samples.last().map(|sample| sample.divergence_status),
        last_divergence_reason: samples
            .last()
            .map(|sample| sample.divergence_reason.clone()),
    }
}

pub fn calculate_public_series_metrics(samples: &[PostBeatSample]) -> PublicSeriesMetrics {
    let summary = summarize_post_beat_series(samples);
    if samples.len() < MIN_PUBLIC_SERIES_METRIC_SAMPLES {
        return PublicSeriesMetrics {
            sample_count: samples.len(),
            binance_delta_last: summary.last_binance_delta,
            binance_delta_max: summary.max_binance_delta,
            binance_delta_min: summary.min_binance_delta,
            binance_volatility_stddev: None,
            binance_direction_bias: "INSUFFICIENT_DATA".to_string(),
            binance_accumulated_move: None,
            binance_largest_move: None,
            binance_smallest_move: None,
            binance_velocity_per_second: None,
            up_delta_last: summary.last_up_delta,
            down_delta_last: summary.last_down_delta,
            up_reaction_strength: None,
            down_reaction_strength: None,
            up_reaction_velocity_per_second: None,
            down_reaction_velocity_per_second: None,
            polymarket_reaction_direction: PolymarketReactionDirection::InsufficientData,
            reaction_quality: "INSUFFICIENT_DATA".to_string(),
            visual_lag_status: "INSUFFICIENT_DATA".to_string(),
            divergence_status: ObservationalDivergenceStatus::InsufficientData,
            divergence_reason: format!(
                "INSUFFICIENT_DATA: requer ao menos {MIN_PUBLIC_SERIES_METRIC_SAMPLES} amostras publicas pos-beat"
            ),
            ofi_status: "OFI_PUBLIC_INSUFFICIENT_DATA: serie curta demais".to_string(),
            ofi_value: None,
            cvd_status: "CVD_PUBLIC_INSUFFICIENT_SOURCE: serie atual nao contem fluxo publico de trades"
                .to_string(),
            cvd_value: None,
            metrics_status: SourceStatus::InsufficientData,
            metrics_reason: "serie pos-beat insuficiente para metricas publicas".to_string(),
        };
    }

    let binance_values =
        decimal_values(samples, |sample| sample.binance_delta_from_beat.as_deref());
    let up_values = decimal_values(samples, |sample| sample.up_delta_from_beat.as_deref());
    let down_values = decimal_values(samples, |sample| sample.down_delta_from_beat.as_deref());

    let binance_volatility_stddev = decimal_stddev(&binance_values);
    let binance_accumulated_move = first_last_delta(&binance_values);
    let binance_velocity_per_second = velocity_per_second(samples, &binance_values);
    let up_reaction_velocity_per_second = velocity_per_second(samples, &up_values);
    let down_reaction_velocity_per_second = velocity_per_second(samples, &down_values);
    let polymarket_reaction_direction = polymarket_reaction_from_deltas(
        summary.last_up_delta.as_deref(),
        summary.last_down_delta.as_deref(),
    );
    let binance_direction_bias = direction_bias(&binance_values);
    let reaction_quality = reaction_quality(
        summary
            .last_binance_direction
            .unwrap_or(BinanceMoveDirection::InsufficientData),
        polymarket_reaction_direction,
    );
    let visual_lag_status = visual_lag_status(
        summary
            .last_binance_direction
            .unwrap_or(BinanceMoveDirection::InsufficientData),
        polymarket_reaction_direction,
    );
    let (divergence_status, divergence_reason) = classify_observational_divergence(
        summary
            .last_binance_direction
            .unwrap_or(BinanceMoveDirection::InsufficientData),
        polymarket_reaction_direction,
        decimal_abs(summary.last_binance_delta.as_deref()).as_deref(),
        decimal_abs(summary.last_up_delta.as_deref()).as_deref(),
        decimal_abs(summary.last_down_delta.as_deref()).as_deref(),
    );
    let (ofi_status, ofi_value) = calculate_public_ofi(samples);

    PublicSeriesMetrics {
        sample_count: samples.len(),
        binance_delta_last: summary.last_binance_delta,
        binance_delta_max: summary.max_binance_delta,
        binance_delta_min: summary.min_binance_delta,
        binance_volatility_stddev,
        binance_direction_bias,
        binance_accumulated_move,
        binance_largest_move: extreme_value(&binance_values, DecimalExtreme::Max),
        binance_smallest_move: extreme_value(&binance_values, DecimalExtreme::Min),
        binance_velocity_per_second,
        up_delta_last: summary.last_up_delta.clone(),
        down_delta_last: summary.last_down_delta.clone(),
        up_reaction_strength: decimal_abs(summary.last_up_delta.as_deref()),
        down_reaction_strength: decimal_abs(summary.last_down_delta.as_deref()),
        up_reaction_velocity_per_second,
        down_reaction_velocity_per_second,
        polymarket_reaction_direction,
        reaction_quality,
        visual_lag_status,
        divergence_status,
        divergence_reason,
        ofi_status,
        ofi_value,
        cvd_status: "CVD_PUBLIC_INSUFFICIENT_SOURCE: serie atual nao contem trade flow publico confiavel; nao simular CVD".to_string(),
        cvd_value: None,
        metrics_status: SourceStatus::Ok,
        metrics_reason:
            "metricas publicas calculadas somente sobre serie pos-beat; observacionais e sem sinal operacional"
                .to_string(),
    }
}

pub fn render_post_beat_series_summary(
    status: PostBeatSeriesStatus,
    samples: &[PostBeatSample],
) -> String {
    let summary = summarize_post_beat_series(samples);
    let public_metrics = calculate_public_series_metrics(samples);
    let mut output = String::new();
    output.push_str("[SERIE TEMPORAL PUBLICA POS-BEAT]\n");
    output.push_str(&format!(
        "series_status={} | samples={} | partial={} | source_unavailable={}\n",
        status,
        summary.samples_count,
        summary.partial_samples_count,
        summary.source_unavailable_samples_count
    ));
    output.push_str(&format!(
        "binance_delta_from_beat: first={} | last={} | max={} | min={}\n",
        display_metric_option(summary.first_binance_delta.as_deref()),
        display_metric_option(summary.last_binance_delta.as_deref()),
        display_metric_option(summary.max_binance_delta.as_deref()),
        display_metric_option(summary.min_binance_delta.as_deref())
    ));
    output.push_str(&format!(
        "up_delta: first={} | last={} | down_delta: first={} | last={}\n",
        display_metric_option(summary.first_up_delta.as_deref()),
        display_metric_option(summary.last_up_delta.as_deref()),
        display_metric_option(summary.first_down_delta.as_deref()),
        display_metric_option(summary.last_down_delta.as_deref())
    ));

    if let Some(last) = samples.last() {
        output.push_str("[MOVIMENTO BINANCE POS-BEAT]\n");
        output.push_str(&format!(
            "beat_binance_price=ASSOCIADO_AO_BEAT | current_binance_price={} | binance_delta_from_beat={} | binance_direction_from_beat={} | binance_move_abs={}\n",
            display_metric_option(last.binance_price.as_deref()),
            display_metric_option(last.binance_delta_from_beat.as_deref()),
            last.binance_direction_from_beat,
            display_metric_option(last.binance_move_abs.as_deref())
        ));
        output.push_str("[REACAO POLYMARKET POS-BEAT]\n");
        output.push_str(&format!(
            "beat_up_mid=ASSOCIADO_AO_BEAT | current_up_mid={} | up_delta_from_beat={} | beat_down_mid=ASSOCIADO_AO_BEAT | current_down_mid={} | down_delta_from_beat={} | polymarket_reaction_direction={}\n",
            display_metric_option(last.up_mid.as_deref()),
            display_metric_option(last.up_delta_from_beat.as_deref()),
            display_metric_option(last.down_mid.as_deref()),
            display_metric_option(last.down_delta_from_beat.as_deref()),
            last.polymarket_reaction_direction
        ));
        output.push_str("[DIVERGENCIA OBSERVACIONAL BINANCE X POLYMARKET]\n");
        output.push_str(&format!(
            "binance_move_abs={} | polymarket_up_move_abs={} | polymarket_down_move_abs={} | divergence_status={} | divergence_reason={}\n",
            display_metric_option(last.binance_move_abs.as_deref()),
            display_metric_option(last.polymarket_up_move_abs.as_deref()),
            display_metric_option(last.polymarket_down_move_abs.as_deref()),
            last.divergence_status,
            last.divergence_reason
        ));
        output.push_str(&format!(
            "polymarket_btc_reference_price={} | polymarket_btc_reference_status={} | visual_thresholds=TODO_CALIBRATION_REQUIRED(binance_abs>={:.4}, polymarket_abs>={:.4})\n",
            display_metric_option(last.polymarket_btc_reference_price.as_deref()),
            last.polymarket_btc_reference_status,
            BINANCE_VISUAL_MOVE_THRESHOLD,
            POLYMARKET_VISUAL_REACTION_THRESHOLD
        ));
        output.push_str(&format!(
            "last_sample={} | slug={} | condition_id={} | remaining_ms={} | binance={} | up_mid={} | down_mid={} | source_status={} | sample_status={}\n",
            last.sample_index,
            last.slug,
            last.condition_id,
            display_i64(last.remaining_ms),
            display_metric_option(last.binance_price.as_deref()),
            display_metric_option(last.up_mid.as_deref()),
            display_metric_option(last.down_mid.as_deref()),
            last.source_status,
            last.sample_status
        ));
    }

    if let Some(status) = summary.last_divergence_status {
        output.push_str(&format!(
            "series_last_binance_direction={} | series_last_polymarket_reaction={} | series_last_divergence_status={} | series_last_divergence_reason={}\n",
            summary
                .last_binance_direction
                .map(|direction| direction.to_string())
                .unwrap_or_else(|| "INSUFFICIENT_DATA".to_string()),
            summary
                .last_polymarket_reaction_direction
                .map(|reaction| reaction.to_string())
                .unwrap_or_else(|| "INSUFFICIENT_DATA".to_string()),
            status,
            summary
                .last_divergence_reason
                .as_deref()
                .unwrap_or("INSUFFICIENT_DATA")
        ));
    }

    output.push_str("[METRICAS PUBLICAS SOBRE SERIE POS-BEAT]\n");
    output.push_str(&format!(
        "metrics_status={} | metrics_reason={} | sample_count={}\n",
        public_metrics.metrics_status, public_metrics.metrics_reason, public_metrics.sample_count
    ));
    output.push_str(&format!(
        "binance_delta_last={} | binance_delta_max={} | binance_delta_min={} | binance_volatility_stddev={} | binance_direction_bias={} | binance_accumulated_move={} | binance_velocity_per_second={}\n",
        display_metric_option(public_metrics.binance_delta_last.as_deref()),
        display_metric_option(public_metrics.binance_delta_max.as_deref()),
        display_metric_option(public_metrics.binance_delta_min.as_deref()),
        display_metric_option(public_metrics.binance_volatility_stddev.as_deref()),
        public_metrics.binance_direction_bias,
        display_metric_option(public_metrics.binance_accumulated_move.as_deref()),
        display_metric_option(public_metrics.binance_velocity_per_second.as_deref())
    ));
    output.push_str(&format!(
        "up_delta_last={} | down_delta_last={} | up_reaction_strength={} | down_reaction_strength={} | up_reaction_velocity_per_second={} | down_reaction_velocity_per_second={} | polymarket_reaction_direction={} | reaction_quality={} | visual_lag_status={}\n",
        display_metric_option(public_metrics.up_delta_last.as_deref()),
        display_metric_option(public_metrics.down_delta_last.as_deref()),
        display_metric_option(public_metrics.up_reaction_strength.as_deref()),
        display_metric_option(public_metrics.down_reaction_strength.as_deref()),
        display_metric_option(public_metrics.up_reaction_velocity_per_second.as_deref()),
        display_metric_option(public_metrics.down_reaction_velocity_per_second.as_deref()),
        public_metrics.polymarket_reaction_direction,
        public_metrics.reaction_quality,
        public_metrics.visual_lag_status
    ));
    output.push_str(&format!(
        "divergence_status={} | divergence_reason={}\n",
        public_metrics.divergence_status, public_metrics.divergence_reason
    ));
    output.push_str(&format!(
        "ofi_status={} | ofi_value={} | cvd_status={} | cvd_value={} | volatility={}\n",
        public_metrics.ofi_status,
        display_metric_option(public_metrics.ofi_value.as_deref()),
        public_metrics.cvd_status,
        display_metric_option(public_metrics.cvd_value.as_deref()),
        display_metric_option(public_metrics.binance_volatility_stddev.as_deref())
    ));
    output.push_str("signal_operacional=NAO_GERADO_PUBLIC_READ_ONLY\n");
    output
}

fn post_beat_source_status(
    snapshot: &CockpitVisualSnapshot,
    up_book: Option<&PolymarketOrderbookSnapshot>,
    down_book: Option<&PolymarketOrderbookSnapshot>,
) -> SourceStatus {
    if snapshot.beat.status != BeatStatus::BeatCaptured {
        return SourceStatus::BlockedByPolicy;
    }

    if snapshot.binance.price.source_status == SourceStatus::SourceUnavailable
        || up_book.is_some_and(|book| book.source_status == SourceStatus::SourceUnavailable)
        || down_book.is_some_and(|book| book.source_status == SourceStatus::SourceUnavailable)
    {
        return SourceStatus::SourceUnavailable;
    }

    if snapshot.binance.price.source_status != SourceStatus::Ok
        || up_book.is_none_or(|book| book.source_status != SourceStatus::Ok)
        || down_book.is_none_or(|book| book.source_status != SourceStatus::Ok)
    {
        return SourceStatus::InsufficientData;
    }

    SourceStatus::Ok
}

fn post_beat_sample_status(
    snapshot: &CockpitVisualSnapshot,
    source_status: SourceStatus,
    binance_delta: &Option<String>,
    up_delta: &Option<String>,
    down_delta: &Option<String>,
) -> PostBeatSampleStatus {
    if snapshot.beat.status != BeatStatus::BeatCaptured {
        return PostBeatSampleStatus::SampleBlockedByPolicy;
    }

    if source_status == SourceStatus::SourceUnavailable {
        return PostBeatSampleStatus::SampleSourceUnavailable;
    }

    if source_status != SourceStatus::Ok
        || binance_delta.is_none()
        || up_delta.is_none()
        || down_delta.is_none()
    {
        return PostBeatSampleStatus::SamplePartialData;
    }

    PostBeatSampleStatus::SampleOk
}

fn first_value<F>(samples: &[PostBeatSample], mut selector: F) -> Option<String>
where
    F: FnMut(&PostBeatSample) -> Option<&str>,
{
    samples
        .iter()
        .find_map(|sample| selector(sample).map(str::to_string))
}

fn last_value<F>(samples: &[PostBeatSample], mut selector: F) -> Option<String>
where
    F: FnMut(&PostBeatSample) -> Option<&str>,
{
    samples
        .iter()
        .rev()
        .find_map(|sample| selector(sample).map(str::to_string))
}

#[derive(Debug, Clone, Copy)]
enum DecimalExtreme {
    Max,
    Min,
}

fn extreme_decimal<F>(
    samples: &[PostBeatSample],
    selector: F,
    extreme: DecimalExtreme,
) -> Option<String>
where
    F: FnMut(&PostBeatSample) -> Option<&str>,
{
    let mut values = samples
        .iter()
        .filter_map(selector)
        .filter_map(parse_decimal)
        .collect::<Vec<_>>();

    values.sort_by(|left, right| left.total_cmp(right));
    let value = match extreme {
        DecimalExtreme::Max => values.last().copied(),
        DecimalExtreme::Min => values.first().copied(),
    }?;

    Some(format!("{value:.4}"))
}

fn decimal_values<F>(samples: &[PostBeatSample], selector: F) -> Vec<f64>
where
    F: FnMut(&PostBeatSample) -> Option<&str>,
{
    samples
        .iter()
        .filter_map(selector)
        .filter_map(parse_decimal)
        .collect()
}

fn decimal_stddev(values: &[f64]) -> Option<String> {
    if values.len() < MIN_PUBLIC_SERIES_METRIC_SAMPLES {
        return None;
    }

    let mean = values.iter().sum::<f64>() / values.len() as f64;
    let variance = values
        .iter()
        .map(|value| {
            let diff = value - mean;
            diff * diff
        })
        .sum::<f64>()
        / values.len() as f64;

    Some(format!("{:.4}", variance.sqrt()))
}

fn first_last_delta(values: &[f64]) -> Option<String> {
    let first = values.first()?;
    let last = values.last()?;
    Some(format!("{:.4}", last - first))
}

fn extreme_value(values: &[f64], extreme: DecimalExtreme) -> Option<String> {
    let mut sorted = values.to_vec();
    sorted.sort_by(|left, right| left.total_cmp(right));
    let value = match extreme {
        DecimalExtreme::Max => sorted.last().copied(),
        DecimalExtreme::Min => sorted.first().copied(),
    }?;

    Some(format!("{value:.4}"))
}

fn velocity_per_second(samples: &[PostBeatSample], values: &[f64]) -> Option<String> {
    let first_sample = samples.first()?;
    let last_sample = samples.last()?;
    let elapsed_ms = last_sample
        .captured_at_unix_ms
        .checked_sub(first_sample.captured_at_unix_ms)?;
    if elapsed_ms == 0 {
        return None;
    }

    let first = values.first()?;
    let last = values.last()?;
    let elapsed_seconds = elapsed_ms as f64 / 1000.0;
    Some(format!("{:.6}", (last - first) / elapsed_seconds))
}

fn direction_bias(values: &[f64]) -> String {
    let Some(first) = values.first() else {
        return "INSUFFICIENT_DATA".to_string();
    };
    let Some(last) = values.last() else {
        return "INSUFFICIENT_DATA".to_string();
    };
    let delta = last - first;
    if delta >= BINANCE_VISUAL_MOVE_THRESHOLD {
        "UP".to_string()
    } else if delta <= -BINANCE_VISUAL_MOVE_THRESHOLD {
        "DOWN".to_string()
    } else {
        "FLAT".to_string()
    }
}

fn reaction_quality(
    binance_direction: BinanceMoveDirection,
    polymarket_reaction: PolymarketReactionDirection,
) -> String {
    match (binance_direction, polymarket_reaction) {
        (BinanceMoveDirection::Up, PolymarketReactionDirection::UpRepriced)
        | (BinanceMoveDirection::Down, PolymarketReactionDirection::DownRepriced) => {
            "COERENTE_OBSERVACIONAL".to_string()
        }
        (BinanceMoveDirection::Up, PolymarketReactionDirection::DownRepriced)
        | (BinanceMoveDirection::Down, PolymarketReactionDirection::UpRepriced) => {
            "INVERSA_OBSERVACIONAL".to_string()
        }
        (
            BinanceMoveDirection::Up | BinanceMoveDirection::Down,
            PolymarketReactionDirection::Flat,
        ) => "FRACA_OU_ATRASADA_OBSERVACIONAL".to_string(),
        (
            BinanceMoveDirection::Flat,
            PolymarketReactionDirection::UpRepriced | PolymarketReactionDirection::DownRepriced,
        ) => "RUIDOSA_SEM_MOVIMENTO_BINANCE".to_string(),
        (_, PolymarketReactionDirection::Mixed) => "RUIDOSA_MISTA".to_string(),
        (BinanceMoveDirection::InsufficientData, _)
        | (_, PolymarketReactionDirection::InsufficientData) => "INSUFFICIENT_DATA".to_string(),
        _ => "FLAT_OBSERVACIONAL".to_string(),
    }
}

fn visual_lag_status(
    binance_direction: BinanceMoveDirection,
    polymarket_reaction: PolymarketReactionDirection,
) -> String {
    match (binance_direction, polymarket_reaction) {
        (
            BinanceMoveDirection::Up,
            PolymarketReactionDirection::Flat | PolymarketReactionDirection::DownRepriced,
        )
        | (
            BinanceMoveDirection::Down,
            PolymarketReactionDirection::Flat | PolymarketReactionDirection::UpRepriced,
        ) => "POSSIVEL_ATRASO_VISUAL_POLYMARKET".to_string(),
        (
            BinanceMoveDirection::Flat,
            PolymarketReactionDirection::UpRepriced | PolymarketReactionDirection::DownRepriced,
        ) => "POLY_REPRECIFICOU_SEM_MOVIMENTO_BINANCE_RELEVANTE".to_string(),
        (BinanceMoveDirection::InsufficientData, _)
        | (_, PolymarketReactionDirection::InsufficientData) => "INSUFFICIENT_DATA".to_string(),
        _ => "SEM_ATRASO_VISUAL_RELEVANTE".to_string(),
    }
}

fn calculate_public_ofi(samples: &[PostBeatSample]) -> (String, Option<String>) {
    if samples.len() < MIN_PUBLIC_SERIES_METRIC_SAMPLES {
        return (
            "OFI_PUBLIC_INSUFFICIENT_DATA: requer mais amostras de book publico".to_string(),
            None,
        );
    }

    let mut ofi = 0.0;
    let mut transitions = 0usize;
    for pair in samples.windows(2) {
        let previous = &pair[0];
        let current = &pair[1];
        let Some(previous_up_bid) = previous.up_bid.as_deref().and_then(parse_decimal) else {
            continue;
        };
        let Some(current_up_bid) = current.up_bid.as_deref().and_then(parse_decimal) else {
            continue;
        };
        let Some(previous_up_ask) = previous.up_ask.as_deref().and_then(parse_decimal) else {
            continue;
        };
        let Some(current_up_ask) = current.up_ask.as_deref().and_then(parse_decimal) else {
            continue;
        };
        let bid_depth_delta = current.up_depth_bids as f64 - previous.up_depth_bids as f64;
        let ask_depth_delta = current.up_depth_asks as f64 - previous.up_depth_asks as f64;
        let bid_price_component = current_up_bid - previous_up_bid;
        let ask_price_component = previous_up_ask - current_up_ask;
        ofi += bid_depth_delta - ask_depth_delta + bid_price_component + ask_price_component;
        transitions = transitions.saturating_add(1);
    }

    if transitions == 0 {
        return (
            "OFI_PUBLIC_INSUFFICIENT_DATA: bid/ask/depth publico insuficiente ao longo da serie"
                .to_string(),
            None,
        );
    }

    (
        "OFI_PUBLIC_OBSERVATIONAL_FROM_TOP_BOOK_DEPTH".to_string(),
        Some(format!("{ofi:.4}")),
    )
}

fn unavailable_metrics(reason: &str) -> ComputedMetricsSnapshot {
    ComputedMetricsSnapshot {
        delta_binance_vs_polymarket: "INSUFFICIENT_DATA".to_string(),
        ofi: "INSUFFICIENT_DATA".to_string(),
        cvd: "INSUFFICIENT_DATA".to_string(),
        volatility_stddev: "INSUFFICIENT_DATA".to_string(),
        beat_reference: "INSUFFICIENT_DATA".to_string(),
        calculation_status: SourceStatus::InsufficientData,
        calculation_reason: reason.to_string(),
    }
}

fn visual_state(
    binance: &BinanceVisualSnapshot,
    discovery: &MarketDiscoverySnapshot,
    orderbooks: &[PolymarketOrderbookSnapshot],
) -> VisualState {
    if discovery.result == MarketDiscoveryResult::MarketDiscoveryUncertain {
        return VisualState::BlockedSafe;
    }

    if binance.price.source_status == SourceStatus::Ok
        && discovery.result == MarketDiscoveryResult::MarketFoundConfident
        && orderbooks
            .iter()
            .all(|book| book.source_status == SourceStatus::Ok)
    {
        return VisualState::PublicDataLive;
    }

    if binance.price.source_status == SourceStatus::Ok
        || discovery.source_status == SourceStatus::Ok
    {
        return VisualState::PublicDataPartial;
    }

    VisualState::Degraded
}

pub fn render_cockpit_snapshot(snapshot: &CockpitVisualSnapshot) -> String {
    let mut output = String::new();
    output.push_str("POLY-VORTEX | FASE 30 | COCKPIT PUBLIC_READ_ONLY\n");
    output.push_str("================================================\n");
    output.push_str(&format!("Estado visual: {}\n", snapshot.visual_state));
    output.push_str("Modo operacional: PUBLIC_READ_ONLY OBSERVACIONAL\n");
    output.push_str(&format!(
        "Snapshot local: {} ms unix\n\n",
        snapshot.created_at_unix_ms
    ));

    output.push_str("[BINANCE BTCUSDT]\n");
    output.push_str(&format!(
        "Preco: {} | status={} | latencia={}ms | idade={}ms\n",
        display_option(snapshot.binance.price.value.as_deref()),
        snapshot.binance.price.source_status,
        display_u128(snapshot.binance.price.latency_ms),
        display_u128(snapshot.binance.price.data_age_ms)
    ));
    output.push_str(&format!(
        "Best bid: {} | Best ask: {} | Spread: {} | orderbook_status={} | latencia={}ms\n\n",
        display_option(snapshot.binance.best_bid.as_deref()),
        display_option(snapshot.binance.best_ask.as_deref()),
        display_option(snapshot.binance.spread.as_deref()),
        snapshot.binance.orderbook_status,
        display_u128(snapshot.binance.orderbook_latency_ms)
    ));

    output.push_str("[POLYMARKET CLOB PUBLIC TIME]\n");
    output.push_str(&format!(
        "Server time: {} | status={} | latencia={}ms\n\n",
        display_option(snapshot.polymarket_time.value.as_deref()),
        snapshot.polymarket_time.source_status,
        display_u128(snapshot.polymarket_time.latency_ms)
    ));

    output.push_str("[POLYMARKET BTC UP/DOWN 5MIN - DESCOBERTA PUBLICA]\n");
    output.push_str(&format!(
        "Resultado: {} | confianca={} | status={} | latencia={}ms\n",
        snapshot.market_discovery.result,
        snapshot.market_discovery.confidence_score,
        snapshot.market_discovery.source_status,
        display_u128(snapshot.market_discovery.latency_ms)
    ));
    output.push_str(&format!(
        "Mercado atual: {}\nSlug atual: {}\nCondition ID atual: {}\nOutcomes atuais: {}\nToken IDs atuais: {}\nTempo restante atual: {}ms\nProximo candidato: {}\nSlug proximo: {}\nMotivo: {}\n\n",
        display_option(snapshot.market_discovery.current_market_title.as_deref()),
        display_option(snapshot.market_discovery.current_slug.as_deref()),
        display_option(snapshot.market_discovery.current_condition_id.as_deref()),
        display_vec(&snapshot.market_discovery.current_outcomes),
        display_vec(&snapshot.market_discovery.current_token_ids),
        display_i64(snapshot.market_discovery.current_time_remaining_ms),
        display_option(snapshot.market_discovery.next_market_title.as_deref()),
        display_option(snapshot.market_discovery.next_slug.as_deref()),
        snapshot.market_discovery.discovery_reason
    ));
    output.push_str("[CANDIDATOS ANALISADOS]\n");
    if snapshot.market_discovery.candidates.is_empty() {
        output.push_str("Nenhum candidato retornado por Gamma /events\n\n");
    } else {
        for candidate in &snapshot.market_discovery.candidates {
            output.push_str(&format!(
                "classificacao={} | score={} | event={} | market={} | titulo={} | start={} | end={} | seconds_remaining={} | durationMinutes={} | acceptingOrders={} | enableOrderBook={} | conditionId={} | clobTokenIds={} | outcomes={} | rejeicao={}\n",
                candidate.classification,
                candidate.score,
                display_option(candidate.event_slug.as_deref()),
                display_option(candidate.market_slug.as_deref()),
                display_option(candidate.title.as_deref()),
                display_option(candidate.start_date.as_deref()),
                display_option(candidate.end_date.as_deref()),
                display_i64(candidate.seconds_remaining),
                display_f64(candidate.duration_minutes),
                display_bool(candidate.accepting_orders),
                display_bool(candidate.enable_order_book),
                if candidate.condition_id_present { "presente" } else { "ausente" },
                candidate.clob_token_ids_status,
                candidate.outcomes_status,
                candidate.rejection_reason
            ));
        }
        output.push('\n');
    }

    output.push_str("[POLYMARKET ORDERBOOK PUBLICO]\n");
    if snapshot.orderbooks.is_empty() {
        output
            .push_str("Orderbook: INDISPONIVEL/BLOQUEADO por descoberta sem confianca >= 98%\n\n");
    } else {
        for book in &snapshot.orderbooks {
            output.push_str(&format!(
                "{} | token={} | bid={} | ask={} | spread={} | bids={} | asks={} | tick={} | min={} | last={} | status={} | latencia={}ms | idade={}ms\n",
                book.outcome,
                abbreviate(&book.token_id),
                display_option(book.best_bid.as_deref()),
                display_option(book.best_ask.as_deref()),
                display_option(book.spread.as_deref()),
                book.depth_bids,
                book.depth_asks,
                display_option(book.tick_size.as_deref()),
                display_option(book.min_order_size.as_deref()),
                display_option(book.last_trade_price.as_deref()),
                book.source_status,
                display_u128(book.latency_ms),
                display_u128(book.data_age_ms)
            ));
        }
        output.push('\n');
    }

    output.push_str("[BEAT 4:58]\n");
    output.push_str(&format!(
        "Status: {} | alvo={}ms | tolerancia=+/-{}ms | remaining_ms={} | capturado_em={}ms\n",
        snapshot.beat.status,
        snapshot.beat.target_remaining_ms,
        snapshot.beat.tolerance_ms,
        display_i64(snapshot.beat.beat_remaining_ms),
        display_u128(snapshot.beat.beat_captured_at_unix_ms)
    ));
    output.push_str(&format!(
        "Mercado beat: {} | condition_id={} | token_ids={}\n",
        display_option(snapshot.beat.beat_slug.as_deref()),
        display_option(snapshot.beat.beat_condition_id.as_deref()),
        display_vec(&snapshot.beat.beat_token_ids)
    ));
    output.push_str(&format!(
        "Binance beat: {} | Up bid/ask/mid={}/{}/{} | Down bid/ask/mid={}/{}/{}\n",
        display_option(snapshot.beat.beat_binance_price.as_deref()),
        display_option(snapshot.beat.beat_polymarket_up_bid.as_deref()),
        display_option(snapshot.beat.beat_polymarket_up_ask.as_deref()),
        display_option(snapshot.beat.beat_polymarket_up_mid.as_deref()),
        display_option(snapshot.beat.beat_polymarket_down_bid.as_deref()),
        display_option(snapshot.beat.beat_polymarket_down_ask.as_deref()),
        display_option(snapshot.beat.beat_polymarket_down_mid.as_deref())
    ));
    output.push_str(&format!("Motivo beat: {}\n\n", snapshot.beat.reason));

    output.push_str("[METRICAS]\n");
    output.push_str(&format!(
        "Delta Binance desde beat: {} | OFI: {} | CVD: {} | Volatilidade: {} | Beat: {} | status={} | motivo={}\n",
        snapshot.computed_metrics.delta_binance_vs_polymarket,
        snapshot.computed_metrics.ofi,
        snapshot.computed_metrics.cvd,
        snapshot.computed_metrics.volatility_stddev,
        snapshot.computed_metrics.beat_reference,
        snapshot.computed_metrics.calculation_status,
        snapshot.computed_metrics.calculation_reason
    ));
    output.push_str("Divergencia Binance x Polymarket: OBSERVACIONAL_APENAS; requer serie pos-beat e calibracao futura; signal_operacional=NAO_GERADO_PUBLIC_READ_ONLY\n\n");

    output.push_str("[SEGURANCA / BLOQUEIOS]\n");
    output.push_str(&format!(
        "AUTH-BLOCKER-001={} | BLOCKER-001={} | CLOB privado bloqueado={} | /data/orders bloqueado={} | /trades autenticado bloqueado={}\n",
        active(snapshot.blockers.auth_blocker_001_active),
        active(snapshot.blockers.blocker_001_active),
        active(snapshot.blockers.clob_private_blocked),
        active(snapshot.blockers.data_orders_blocked),
        active(snapshot.blockers.authenticated_trades_blocked)
    ));
    output.push_str(&format!(
        "User Channel autenticado bloqueado={} | private key bloqueada={} | CLOB L2 real bloqueado={} | ordem real bloqueada={} | cancelamento real bloqueado={} | LIVE_TRADING bloqueado={}\n",
        active(snapshot.blockers.user_channel_authenticated_blocked),
        active(snapshot.blockers.private_key_blocked),
        active(snapshot.blockers.clob_l2_real_blocked),
        active(snapshot.blockers.real_order_blocked),
        active(snapshot.blockers.real_cancel_blocked),
        active(snapshot.blockers.live_trading_blocked)
    ));
    output.push_str(&format!(
        "is_tradable={} | can_send_orders={} | can_cancel_orders={} | env_lido={} | credenciais_usadas={} | private_key_usada={} | headers_auth={} | chamada_privada={} | chamada_mutavel={}\n\n",
        snapshot.data_quality.is_tradable,
        snapshot.data_quality.can_send_orders,
        snapshot.data_quality.can_cancel_orders,
        snapshot.security.env_read,
        snapshot.security.credentials_used,
        snapshot.security.private_key_used,
        snapshot.security.authenticated_header_used,
        snapshot.security.private_endpoint_called,
        snapshot.security.mutable_endpoint_called
    ));

    output.push_str("[ENDPOINTS PUBLICOS CHAMADOS]\n");
    for endpoint in &snapshot.security.endpoints_called {
        output.push_str("- ");
        output.push_str(endpoint);
        output.push('\n');
    }

    output
}

pub fn render_visual_dashboard(
    snapshot: &CockpitVisualSnapshot,
    cycle: u64,
    elapsed_ms: u128,
    next_poll_ms: u64,
    series_status: PostBeatSeriesStatus,
    samples: &[PostBeatSample],
) -> String {
    let current_up_mid = current_orderbook_mid(snapshot, "up");
    let current_down_mid = current_orderbook_mid(snapshot, "down");
    let binance_delta = decimal_delta(
        snapshot.binance.price.value.as_deref(),
        snapshot.beat.beat_binance_price.as_deref(),
    );
    let delta_up = decimal_delta(
        current_up_mid.as_deref(),
        snapshot.beat.beat_polymarket_up_mid.as_deref(),
    );
    let delta_down = decimal_delta(
        current_down_mid.as_deref(),
        snapshot.beat.beat_polymarket_down_mid.as_deref(),
    );
    let binance_direction = binance_direction_from_delta(binance_delta.as_deref());
    let polymarket_reaction =
        polymarket_reaction_from_deltas(delta_up.as_deref(), delta_down.as_deref());
    let (divergence_status, divergence_reason) = classify_observational_divergence(
        binance_direction,
        polymarket_reaction,
        decimal_abs(binance_delta.as_deref()).as_deref(),
        decimal_abs(delta_up.as_deref()).as_deref(),
        decimal_abs(delta_down.as_deref()).as_deref(),
    );
    let metrics = calculate_public_series_metrics(samples);

    let mut output = String::new();
    output.push_str("POLY-VORTEX | FASE 30 | VISUAL LOCAL PUBLIC_READ_ONLY\n");
    output.push_str("====================================================\n");
    output.push_str(&format!(
        "cycle={} | elapsed={}ms | next_poll={}ms | visual_state={} | signal_operacional=NAO_GERADO_PUBLIC_READ_ONLY\n",
        cycle, elapsed_ms, next_poll_ms, snapshot.visual_state
    ));
    output.push_str(&format!(
        "PUBLIC_READ_ONLY=true | is_tradable={} | can_send_orders={} | can_cancel_orders={} | env_lido={} | credenciais_usadas={} | private_key_usada={} | headers_auth={} | chamada_privada={} | chamada_mutavel={}\n\n",
        snapshot.data_quality.is_tradable,
        snapshot.data_quality.can_send_orders,
        snapshot.data_quality.can_cancel_orders,
        snapshot.security.env_read,
        snapshot.security.credentials_used,
        snapshot.security.private_key_used,
        snapshot.security.authenticated_header_used,
        snapshot.security.private_endpoint_called,
        snapshot.security.mutable_endpoint_called
    ));

    output.push_str("[BINANCE BTCUSDT - REFERENCIA EXTERNA]\n");
    output.push_str(&format!(
        "price={} | bid={} | ask={} | spread={} | ticker_status={} | book_status={} | latencias ticker/book={}ms/{}ms\n\n",
        display_option(snapshot.binance.price.value.as_deref()),
        display_option(snapshot.binance.best_bid.as_deref()),
        display_option(snapshot.binance.best_ask.as_deref()),
        display_option(snapshot.binance.spread.as_deref()),
        snapshot.binance.price.source_status,
        snapshot.binance.orderbook_status,
        display_u128(snapshot.binance.price.latency_ms),
        display_u128(snapshot.binance.orderbook_latency_ms)
    ));

    output.push_str("[POLYMARKET BTC UP/DOWN 5M - MERCADO ALVO]\n");
    output.push_str(&format!(
        "result={} | confidence={} | remaining_ms={} | current_slug={} | next_slug={}\n",
        snapshot.market_discovery.result,
        snapshot.market_discovery.confidence_score,
        display_i64(snapshot.market_discovery.current_time_remaining_ms),
        display_option(snapshot.market_discovery.current_slug.as_deref()),
        display_option(snapshot.market_discovery.next_slug.as_deref())
    ));
    output.push_str(&format!(
        "title={} | condition_id={} | outcomes={} | tokens={}\n\n",
        display_option(snapshot.market_discovery.current_market_title.as_deref()),
        display_option(snapshot.market_discovery.current_condition_id.as_deref()),
        display_vec(&snapshot.market_discovery.current_outcomes),
        display_vec(&snapshot.market_discovery.current_token_ids)
    ));

    output.push_str("[ORDERBOOK PUBLICO POLYMARKET]\n");
    if snapshot.orderbooks.is_empty() {
        output.push_str("status=BLOCKED_BY_POLICY_OR_INSUFFICIENT_DATA | motivo=mercado nao confirmado ou book indisponivel\n\n");
    } else {
        for book in &snapshot.orderbooks {
            output.push_str(&format!(
                "{} | token={} | bid={} | ask={} | mid={} | spread={} | depth_bids={} | depth_asks={} | status={} | latencia={}ms\n",
                book.outcome,
                abbreviate(&book.token_id),
                display_option(book.best_bid.as_deref()),
                display_option(book.best_ask.as_deref()),
                display_metric_option(orderbook_mid(book).as_deref()),
                display_option(book.spread.as_deref()),
                book.depth_bids,
                book.depth_asks,
                book.source_status,
                display_u128(book.latency_ms)
            ));
        }
        output.push('\n');
    }

    output.push_str("[BEAT 4:58]\n");
    output.push_str(&format!(
        "beat_status={} | target={}ms | tolerance=+/-{}ms | beat_remaining_ms={} | beat_slug={} | beat_condition_id={}\n",
        snapshot.beat.status,
        snapshot.beat.target_remaining_ms,
        snapshot.beat.tolerance_ms,
        display_i64(snapshot.beat.beat_remaining_ms),
        display_option(snapshot.beat.beat_slug.as_deref()),
        display_option(snapshot.beat.beat_condition_id.as_deref())
    ));
    output.push_str(&format!(
        "beat_binance={} | beat_up_mid={} | beat_down_mid={} | reason={}\n\n",
        display_option(snapshot.beat.beat_binance_price.as_deref()),
        display_option(snapshot.beat.beat_polymarket_up_mid.as_deref()),
        display_option(snapshot.beat.beat_polymarket_down_mid.as_deref()),
        snapshot.beat.reason
    ));

    output.push_str("[MOVIMENTO BINANCE POS-BEAT]\n");
    output.push_str(&format!(
        "beat_binance_price={} | current_binance_price={} | binance_delta_from_beat={} | binance_direction_from_beat={}\n\n",
        display_option(snapshot.beat.beat_binance_price.as_deref()),
        display_option(snapshot.binance.price.value.as_deref()),
        display_metric_option(binance_delta.as_deref()),
        binance_direction
    ));

    output.push_str("[REACAO POLYMARKET POS-BEAT - PRECOS PROBABILISTICOS]\n");
    output.push_str(&format!(
        "beat_up_mid={} | current_up_mid={} | up_delta_from_beat={} | beat_down_mid={} | current_down_mid={} | down_delta_from_beat={} | reaction={}\n\n",
        display_option(snapshot.beat.beat_polymarket_up_mid.as_deref()),
        display_metric_option(current_up_mid.as_deref()),
        display_metric_option(delta_up.as_deref()),
        display_option(snapshot.beat.beat_polymarket_down_mid.as_deref()),
        display_metric_option(current_down_mid.as_deref()),
        display_metric_option(delta_down.as_deref()),
        polymarket_reaction
    ));

    output.push_str("[DIVERGENCIA OBSERVACIONAL BINANCE X POLYMARKET]\n");
    output.push_str(&format!(
        "status={} | reason={} | polymarket_btc_reference_status=NOT_PUBLICLY_AVAILABLE\n\n",
        divergence_status, divergence_reason
    ));

    output.push_str("[SERIE TEMPORAL E METRICAS PUBLICAS]\n");
    output.push_str(&format!(
        "series_status={} | sample_count={} | metrics_status={} | binance_volatility_stddev={} | binance_direction_bias={} | ofi_status={} | ofi_value={} | cvd_status={} | cvd_value={}\n\n",
        series_status,
        samples.len(),
        metrics.metrics_status,
        display_metric_option(metrics.binance_volatility_stddev.as_deref()),
        metrics.binance_direction_bias,
        metrics.ofi_status,
        display_metric_option(metrics.ofi_value.as_deref()),
        metrics.cvd_status,
        display_metric_option(metrics.cvd_value.as_deref())
    ));

    output.push_str("[BLOQUEIOS ATIVOS]\n");
    output.push_str(&format!(
        "AUTH-BLOCKER-001={} | BLOCKER-001={} | CLOB_PRIVADO={} | DATA_ORDERS={} | TRADES_AUTH={} | USER_CHANNEL_AUTH={} | PRIVATE_KEY={} | CLOB_L2={} | ORDEM_REAL={} | CANCELAMENTO_REAL={} | RELAYER_SUBMIT={} | LIVE_TRADING={}\n",
        active(snapshot.blockers.auth_blocker_001_active),
        active(snapshot.blockers.blocker_001_active),
        active(snapshot.blockers.clob_private_blocked),
        active(snapshot.blockers.data_orders_blocked),
        active(snapshot.blockers.authenticated_trades_blocked),
        active(snapshot.blockers.user_channel_authenticated_blocked),
        active(snapshot.blockers.private_key_blocked),
        active(snapshot.blockers.clob_l2_real_blocked),
        active(snapshot.blockers.real_order_blocked),
        active(snapshot.blockers.real_cancel_blocked),
        active(snapshot.blockers.relayer_submit_blocked),
        active(snapshot.blockers.live_trading_blocked)
    ));

    output
}

pub fn render_web_snapshot_json(
    snapshot: &CockpitVisualSnapshot,
    cycle: u64,
    elapsed_ms: u128,
    next_poll_ms: u64,
    series_status: PostBeatSeriesStatus,
    samples: &[PostBeatSample],
) -> String {
    let current_up_mid = current_orderbook_mid(snapshot, "up");
    let current_down_mid = current_orderbook_mid(snapshot, "down");
    let binance_delta = decimal_delta(
        snapshot.binance.price.value.as_deref(),
        snapshot.beat.beat_binance_price.as_deref(),
    );
    let delta_up = decimal_delta(
        current_up_mid.as_deref(),
        snapshot.beat.beat_polymarket_up_mid.as_deref(),
    );
    let delta_down = decimal_delta(
        current_down_mid.as_deref(),
        snapshot.beat.beat_polymarket_down_mid.as_deref(),
    );
    let binance_direction = binance_direction_from_delta(binance_delta.as_deref());
    let polymarket_reaction =
        polymarket_reaction_from_deltas(delta_up.as_deref(), delta_down.as_deref());
    let (divergence_status, divergence_reason) = classify_observational_divergence(
        binance_direction,
        polymarket_reaction,
        decimal_abs(binance_delta.as_deref()).as_deref(),
        decimal_abs(delta_up.as_deref()).as_deref(),
        decimal_abs(delta_down.as_deref()).as_deref(),
    );
    let metrics = calculate_public_series_metrics(samples);

    let orderbooks = snapshot
        .orderbooks
        .iter()
        .map(|book| {
            serde_json::json!({
                "outcome": book.outcome,
                "token_id": book.token_id,
                "token_id_short": abbreviate(&book.token_id),
                "bid": book.best_bid,
                "ask": book.best_ask,
                "mid": orderbook_mid(book),
                "spread": book.spread,
                "depth_bids": book.depth_bids,
                "depth_asks": book.depth_asks,
                "status": book.source_status.to_string(),
                "latency_ms": book.latency_ms,
            })
        })
        .collect::<Vec<_>>();

    let current_slug = snapshot.market_discovery.current_slug.clone();
    let polymarket_url = current_slug
        .as_ref()
        .map(|slug| format!("https://polymarket.com/pt/event/{slug}"));

    serde_json::json!({
        "phase": "FASE 30.2",
        "mode": "WEB_LOCAL_PUBLIC_READ_ONLY",
        "cycle": cycle,
        "elapsed_ms": elapsed_ms,
        "next_poll_ms": next_poll_ms,
        "created_at_unix_ms": snapshot.created_at_unix_ms.to_string(),
        "visual_state": snapshot.visual_state.to_string(),
        "signal_operacional": "NAO_GERADO_PUBLIC_READ_ONLY",
        "links": {
            "polymarket_current": polymarket_url,
            "binance_btcusdt": "https://www.binance.com/en/trade/BTC_USDT",
        },
        "binance": {
            "symbol": snapshot.binance.symbol,
            "price": snapshot.binance.price.value,
            "bid": snapshot.binance.best_bid,
            "ask": snapshot.binance.best_ask,
            "spread": snapshot.binance.spread,
            "ticker_status": snapshot.binance.price.source_status.to_string(),
            "book_status": snapshot.binance.orderbook_status.to_string(),
            "ticker_latency_ms": snapshot.binance.price.latency_ms,
            "book_latency_ms": snapshot.binance.orderbook_latency_ms,
            "beat_price": snapshot.beat.beat_binance_price,
            "delta_from_beat": binance_delta,
            "direction_from_beat": binance_direction.to_string(),
        },
        "polymarket": {
            "result": snapshot.market_discovery.result.to_string(),
            "confidence_score": snapshot.market_discovery.confidence_score,
            "title": snapshot.market_discovery.current_market_title,
            "current_slug": current_slug,
            "next_slug": snapshot.market_discovery.next_slug,
            "remaining_ms": snapshot.market_discovery.current_time_remaining_ms,
            "condition_id": snapshot.market_discovery.current_condition_id,
            "outcomes": snapshot.market_discovery.current_outcomes,
            "token_ids": snapshot.market_discovery.current_token_ids,
            "token_ids_short": snapshot.market_discovery.current_token_ids.iter().map(|token| abbreviate(token)).collect::<Vec<_>>(),
            "source_status": snapshot.market_discovery.source_status.to_string(),
            "latency_ms": snapshot.market_discovery.latency_ms,
        },
        "orderbooks": orderbooks,
        "beat": {
            "status": snapshot.beat.status.to_string(),
            "target_remaining_ms": snapshot.beat.target_remaining_ms,
            "tolerance_ms": snapshot.beat.tolerance_ms,
            "beat_remaining_ms": snapshot.beat.beat_remaining_ms,
            "slug": snapshot.beat.beat_slug,
            "condition_id": snapshot.beat.beat_condition_id,
            "token_ids": snapshot.beat.beat_token_ids,
            "binance_price": snapshot.beat.beat_binance_price,
            "up_bid": snapshot.beat.beat_polymarket_up_bid,
            "up_ask": snapshot.beat.beat_polymarket_up_ask,
            "up_mid": snapshot.beat.beat_polymarket_up_mid,
            "down_bid": snapshot.beat.beat_polymarket_down_bid,
            "down_ask": snapshot.beat.beat_polymarket_down_ask,
            "down_mid": snapshot.beat.beat_polymarket_down_mid,
            "reason": snapshot.beat.reason,
        },
        "movement": {
            "beat_binance_price": snapshot.beat.beat_binance_price,
            "current_binance_price": snapshot.binance.price.value,
            "binance_delta_from_beat": binance_delta,
            "binance_direction_from_beat": binance_direction.to_string(),
        },
        "polymarket_reaction": {
            "beat_up_mid": snapshot.beat.beat_polymarket_up_mid,
            "current_up_mid": current_up_mid,
            "up_delta_from_beat": delta_up,
            "beat_down_mid": snapshot.beat.beat_polymarket_down_mid,
            "current_down_mid": current_down_mid,
            "down_delta_from_beat": delta_down,
            "reaction": polymarket_reaction.to_string(),
        },
        "divergence": {
            "status": divergence_status.to_string(),
            "reason": divergence_reason,
            "polymarket_btc_reference_status": "NOT_PUBLICLY_AVAILABLE",
            "notice": "Divergencia observacional; nao e sinal de entrada.",
        },
        "series": {
            "status": series_status.to_string(),
            "sample_count": samples.len(),
            "metrics_status": metrics.metrics_status.to_string(),
            "binance_volatility_stddev": metrics.binance_volatility_stddev,
            "binance_direction_bias": metrics.binance_direction_bias,
            "ofi_status": metrics.ofi_status,
            "ofi_value": metrics.ofi_value,
            "cvd_status": metrics.cvd_status,
            "cvd_value": metrics.cvd_value,
        },
        "security": {
            "public_read_only": snapshot.data_quality.is_public_read_only,
            "is_tradable": snapshot.data_quality.is_tradable,
            "can_send_orders": snapshot.data_quality.can_send_orders,
            "can_cancel_orders": snapshot.data_quality.can_cancel_orders,
            "env_lido": snapshot.security.env_read,
            "credenciais_usadas": snapshot.security.credentials_used,
            "private_key_usada": snapshot.security.private_key_used,
            "headers_auth": snapshot.security.authenticated_header_used,
            "chamada_privada": snapshot.security.private_endpoint_called,
            "chamada_mutavel": snapshot.security.mutable_endpoint_called,
            "auth_blocker_001": active(snapshot.blockers.auth_blocker_001_active),
            "blocker_001": active(snapshot.blockers.blocker_001_active),
            "clob_privado": active(snapshot.blockers.clob_private_blocked),
            "data_orders": active(snapshot.blockers.data_orders_blocked),
            "trades_auth": active(snapshot.blockers.authenticated_trades_blocked),
            "user_channel_auth": active(snapshot.blockers.user_channel_authenticated_blocked),
            "private_key": active(snapshot.blockers.private_key_blocked),
            "clob_l2": active(snapshot.blockers.clob_l2_real_blocked),
            "ordem_real": active(snapshot.blockers.real_order_blocked),
            "cancelamento_real": active(snapshot.blockers.real_cancel_blocked),
            "relayer_submit": active(snapshot.blockers.relayer_submit_blocked),
            "live_trading": active(snapshot.blockers.live_trading_blocked),
        }
    })
    .to_string()
}

pub fn render_watch_beat_status(
    snapshot: &CockpitVisualSnapshot,
    cycle: u64,
    elapsed_ms: u128,
    next_poll_ms: u64,
) -> String {
    let current_up_mid = current_orderbook_mid(snapshot, "up");
    let current_down_mid = current_orderbook_mid(snapshot, "down");
    let delta_up = decimal_delta(
        current_up_mid.as_deref(),
        snapshot.beat.beat_polymarket_up_mid.as_deref(),
    );
    let delta_down = decimal_delta(
        current_down_mid.as_deref(),
        snapshot.beat.beat_polymarket_down_mid.as_deref(),
    );
    let binance_delta = decimal_delta(
        snapshot.binance.price.value.as_deref(),
        snapshot.beat.beat_binance_price.as_deref(),
    );
    let binance_direction = binance_direction_from_delta(binance_delta.as_deref());
    let polymarket_reaction =
        polymarket_reaction_from_deltas(delta_up.as_deref(), delta_down.as_deref());
    let (divergence_status, divergence_reason) = classify_observational_divergence(
        binance_direction,
        polymarket_reaction,
        decimal_abs(binance_delta.as_deref()).as_deref(),
        decimal_abs(delta_up.as_deref()).as_deref(),
        decimal_abs(delta_down.as_deref()).as_deref(),
    );

    let mut output = String::new();
    output.push_str("POLY-VORTEX | FASE 29 | WATCH BEAT PUBLIC_READ_ONLY\n");
    output.push_str(&format!(
        "cycle={} | elapsed={}ms | next_poll={}ms | visual_state={}\n",
        cycle, elapsed_ms, next_poll_ms, snapshot.visual_state
    ));
    output.push_str(&format!(
        "current={} | slug={} | condition_id={} | remaining_ms={} | confidence={}\n",
        display_option(snapshot.market_discovery.current_market_title.as_deref()),
        display_option(snapshot.market_discovery.current_slug.as_deref()),
        display_option(snapshot.market_discovery.current_condition_id.as_deref()),
        display_i64(snapshot.market_discovery.current_time_remaining_ms),
        snapshot.market_discovery.confidence_score
    ));
    output.push_str(&format!(
        "next={} | next_slug={}\n",
        display_option(snapshot.market_discovery.next_market_title.as_deref()),
        display_option(snapshot.market_discovery.next_slug.as_deref())
    ));
    output.push_str(&format!(
        "beat_status={} | target={}ms | tolerance=+/-{}ms | beat_remaining_ms={} | reason={}\n",
        snapshot.beat.status,
        snapshot.beat.target_remaining_ms,
        snapshot.beat.tolerance_ms,
        display_i64(snapshot.beat.beat_remaining_ms),
        snapshot.beat.reason
    ));
    output.push_str(&format!(
        "beat_slug={} | beat_condition_id={} | beat_tokens={}\n",
        display_option(snapshot.beat.beat_slug.as_deref()),
        display_option(snapshot.beat.beat_condition_id.as_deref()),
        display_vec(&snapshot.beat.beat_token_ids)
    ));
    output.push_str("[MOVIMENTO BINANCE POS-BEAT]\n");
    output.push_str(&format!(
        "beat_binance_price={} | current_binance_price={} | binance_delta_from_beat={} | binance_direction_from_beat={}\n",
        display_option(snapshot.beat.beat_binance_price.as_deref()),
        display_option(snapshot.binance.price.value.as_deref()),
        display_metric_option(binance_delta.as_deref()),
        binance_direction
    ));
    output.push_str("[REACAO POLYMARKET POS-BEAT]\n");
    output.push_str(&format!(
        "up_beat_mid={} | up_current_mid={} | delta_up={} | up_bid/ask={}/{}\n",
        display_option(snapshot.beat.beat_polymarket_up_mid.as_deref()),
        display_metric_option(current_up_mid.as_deref()),
        display_metric_option(delta_up.as_deref()),
        display_option(snapshot.beat.beat_polymarket_up_bid.as_deref()),
        display_option(snapshot.beat.beat_polymarket_up_ask.as_deref())
    ));
    output.push_str(&format!(
        "down_beat_mid={} | down_current_mid={} | delta_down={} | down_bid/ask={}/{}\n",
        display_option(snapshot.beat.beat_polymarket_down_mid.as_deref()),
        display_metric_option(current_down_mid.as_deref()),
        display_metric_option(delta_down.as_deref()),
        display_option(snapshot.beat.beat_polymarket_down_bid.as_deref()),
        display_option(snapshot.beat.beat_polymarket_down_ask.as_deref())
    ));
    output.push_str(&format!(
        "polymarket_reaction_direction={} | observacao=precos probabilisticos Up/Down, nao valor BTC\n",
        polymarket_reaction
    ));
    output.push_str("[DIVERGENCIA OBSERVACIONAL BINANCE X POLYMARKET]\n");
    output.push_str(&format!(
        "binance_move_abs={} | polymarket_up_move_abs={} | polymarket_down_move_abs={} | divergence_status={} | divergence_reason={}\n",
        display_metric_option(decimal_abs(binance_delta.as_deref()).as_deref()),
        display_metric_option(decimal_abs(delta_up.as_deref()).as_deref()),
        display_metric_option(decimal_abs(delta_down.as_deref()).as_deref()),
        divergence_status,
        divergence_reason
    ));
    output.push_str(&format!(
        "polymarket_btc_reference_price=INSUFFICIENT_DATA | polymarket_btc_reference_status=NOT_PUBLICLY_AVAILABLE | metric_status={} | metric_reason={}\n",
        snapshot.computed_metrics.calculation_status,
        snapshot.computed_metrics.calculation_reason
    ));
    output.push_str("signal_operacional=NAO_GERADO_PUBLIC_READ_ONLY\n");
    output.push_str(&format!(
        "PUBLIC_READ_ONLY: env_lido={} | credenciais_usadas={} | private_key_usada={} | headers_auth={} | chamada_privada={} | chamada_mutavel={} | send_orders={} | cancel_orders={}\n",
        snapshot.security.env_read,
        snapshot.security.credentials_used,
        snapshot.security.private_key_used,
        snapshot.security.authenticated_header_used,
        snapshot.security.private_endpoint_called,
        snapshot.security.mutable_endpoint_called,
        snapshot.data_quality.can_send_orders,
        snapshot.data_quality.can_cancel_orders
    ));

    output
}

fn current_orderbook_mid(snapshot: &CockpitVisualSnapshot, outcome: &str) -> Option<String> {
    let book = find_orderbook_by_outcome(&snapshot.orderbooks, outcome)?;
    if book.source_status != SourceStatus::Ok {
        return None;
    }

    orderbook_mid(book)
}

fn orderbook_mid(book: &PolymarketOrderbookSnapshot) -> Option<String> {
    decimal_mid(book.best_bid.as_deref(), book.best_ask.as_deref())
}

fn decimal_delta(current: Option<&str>, beat: Option<&str>) -> Option<String> {
    let current = current.and_then(parse_decimal)?;
    let beat = beat.and_then(parse_decimal)?;
    Some(format!("{:.4}", current - beat))
}

fn decimal_abs(value: Option<&str>) -> Option<String> {
    let value = value.and_then(parse_decimal)?;
    Some(format!("{:.4}", value.abs()))
}

fn binance_direction_from_delta(delta: Option<&str>) -> BinanceMoveDirection {
    let Some(delta) = delta.and_then(parse_decimal) else {
        return BinanceMoveDirection::InsufficientData;
    };

    if delta >= BINANCE_VISUAL_MOVE_THRESHOLD {
        BinanceMoveDirection::Up
    } else if delta <= -BINANCE_VISUAL_MOVE_THRESHOLD {
        BinanceMoveDirection::Down
    } else {
        BinanceMoveDirection::Flat
    }
}

fn polymarket_reaction_from_deltas(
    up_delta: Option<&str>,
    down_delta: Option<&str>,
) -> PolymarketReactionDirection {
    let Some(up_delta) = up_delta.and_then(parse_decimal) else {
        return PolymarketReactionDirection::InsufficientData;
    };
    let Some(down_delta) = down_delta.and_then(parse_decimal) else {
        return PolymarketReactionDirection::InsufficientData;
    };

    let up_repriced = up_delta >= POLYMARKET_VISUAL_REACTION_THRESHOLD;
    let down_repriced = down_delta >= POLYMARKET_VISUAL_REACTION_THRESHOLD;
    let up_unpriced = up_delta <= -POLYMARKET_VISUAL_REACTION_THRESHOLD;
    let down_unpriced = down_delta <= -POLYMARKET_VISUAL_REACTION_THRESHOLD;
    let up_flat = up_delta.abs() < POLYMARKET_VISUAL_REACTION_THRESHOLD;
    let down_flat = down_delta.abs() < POLYMARKET_VISUAL_REACTION_THRESHOLD;

    if up_repriced && down_unpriced {
        PolymarketReactionDirection::UpRepriced
    } else if down_repriced && up_unpriced {
        PolymarketReactionDirection::DownRepriced
    } else if up_flat && down_flat {
        PolymarketReactionDirection::Flat
    } else {
        PolymarketReactionDirection::Mixed
    }
}

fn classify_observational_divergence(
    binance_direction: BinanceMoveDirection,
    polymarket_reaction: PolymarketReactionDirection,
    binance_move_abs: Option<&str>,
    polymarket_up_move_abs: Option<&str>,
    polymarket_down_move_abs: Option<&str>,
) -> (ObservationalDivergenceStatus, String) {
    let poly_max_abs = [
        polymarket_up_move_abs.and_then(parse_decimal),
        polymarket_down_move_abs.and_then(parse_decimal),
    ]
    .into_iter()
    .flatten()
    .fold(0.0, f64::max);
    let binance_abs = binance_move_abs.and_then(parse_decimal).unwrap_or_default();

    let status = match (binance_direction, polymarket_reaction) {
        (BinanceMoveDirection::InsufficientData, _)
        | (_, PolymarketReactionDirection::InsufficientData) => {
            ObservationalDivergenceStatus::InsufficientData
        }
        (BinanceMoveDirection::Up, PolymarketReactionDirection::UpRepriced)
        | (BinanceMoveDirection::Down, PolymarketReactionDirection::DownRepriced)
            if poly_max_abs >= POLYMARKET_VISUAL_OVERREACTION_THRESHOLD
                && binance_abs < BINANCE_VISUAL_MOVE_THRESHOLD * 3.0 =>
        {
            ObservationalDivergenceStatus::PolyOverreacted
        }
        (BinanceMoveDirection::Up, PolymarketReactionDirection::UpRepriced)
        | (BinanceMoveDirection::Down, PolymarketReactionDirection::DownRepriced)
        | (BinanceMoveDirection::Flat, PolymarketReactionDirection::Flat) => {
            ObservationalDivergenceStatus::Aligned
        }
        (BinanceMoveDirection::Up, _) | (BinanceMoveDirection::Down, _) => {
            ObservationalDivergenceStatus::BinanceMovedPolyLagging
        }
        (
            BinanceMoveDirection::Flat,
            PolymarketReactionDirection::UpRepriced | PolymarketReactionDirection::DownRepriced,
        ) => ObservationalDivergenceStatus::PolyMovedWithoutBinance,
        (BinanceMoveDirection::Flat, PolymarketReactionDirection::Mixed) => {
            ObservationalDivergenceStatus::MixedOrNoisy
        }
    };

    let reason = match status {
        ObservationalDivergenceStatus::Aligned => {
            "observacional: movimento Binance e reacao probabilistica Polymarket parecem alinhados; sem sinal operacional".to_string()
        }
        ObservationalDivergenceStatus::BinanceMovedPolyLagging => {
            "observacional: Binance moveu desde o beat e Polymarket ainda nao repricou de forma coerente; possivel atraso/ruido, TODO_CALIBRATION_REQUIRED, sem entrada".to_string()
        }
        ObservationalDivergenceStatus::PolyMovedWithoutBinance => {
            "observacional: Polymarket repricou sem movimento Binance relevante; possivel ruido/liquidez/spread, TODO_CALIBRATION_REQUIRED, sem entrada".to_string()
        }
        ObservationalDivergenceStatus::PolyOverreacted => {
            "observacional: Polymarket repricou em magnitude alta para o movimento Binance observado; possivel overreaction visual, TODO_CALIBRATION_REQUIRED, sem entrada".to_string()
        }
        ObservationalDivergenceStatus::MixedOrNoisy => {
            "observacional: comportamento misto ou ruidoso entre Binance e outcomes Polymarket; TODO_CALIBRATION_REQUIRED, sem entrada".to_string()
        }
        ObservationalDivergenceStatus::InsufficientData => {
            "INSUFFICIENT_DATA: divergencia nao calculada sem preco Binance e mids Polymarket pos-beat validos; sem entrada".to_string()
        }
    };

    (status, reason)
}

fn display_metric_option(value: Option<&str>) -> &str {
    value.unwrap_or("INSUFFICIENT_DATA")
}

#[derive(Debug, Clone, PartialEq)]
struct MarketCandidate {
    event_slug: Option<String>,
    market_slug: Option<String>,
    title: Option<String>,
    condition_id: Option<String>,
    token_ids: Vec<String>,
    outcomes: Vec<String>,
    start_date: Option<String>,
    end_date: Option<String>,
    seconds_remaining: Option<i64>,
    duration_minutes: Option<f64>,
    accepting_orders: Option<bool>,
    enable_order_book: Option<bool>,
    score: u8,
    rejection_reason: String,
    classification: CandidateClassification,
}

fn collect_events_response_candidates(
    value: &Value,
    candidates: &mut Vec<MarketCandidate>,
    now_ms: i128,
) {
    if let Some(events) = value.as_array() {
        for event in events {
            collect_event_market_candidates(event, candidates, now_ms);
        }
    } else {
        candidates.push(MarketCandidate {
            event_slug: None,
            market_slug: None,
            title: None,
            condition_id: None,
            token_ids: Vec::new(),
            outcomes: Vec::new(),
            start_date: None,
            end_date: None,
            seconds_remaining: None,
            duration_minutes: None,
            accepting_orders: None,
            enable_order_book: None,
            score: 0,
            rejection_reason: "Gamma /events retornou payload sem lista de eventos".to_string(),
            classification: CandidateClassification::MarketNotFound,
        });
    }
}

fn collect_event_market_candidates(
    event: &Value,
    candidates: &mut Vec<MarketCandidate>,
    now_ms: i128,
) {
    let event_slug = first_string_field(event, &["slug"]);
    let event_title = first_string_field(event, &["title"]);
    let event_start = first_string_field(event, &["startDate", "startDateIso", "startTime"]);
    let event_end = first_string_field(event, &["endDate", "endDateIso"]);

    if let Some(markets) = event.get("markets").and_then(Value::as_array) {
        for market in markets {
            candidates.push(score_event_market_candidate(
                event_slug.clone(),
                event_title.clone(),
                event_start.clone(),
                event_end.clone(),
                market,
                now_ms,
            ));
        }
    }
}

fn score_event_market_candidate(
    event_slug: Option<String>,
    event_title: Option<String>,
    event_start: Option<String>,
    event_end: Option<String>,
    market: &Value,
    now_ms: i128,
) -> MarketCandidate {
    let title = first_string_field(market, &["question", "title"]);
    let market_slug = first_string_field(market, &["slug"]);
    let condition_id = first_string_field(market, &["conditionId", "condition_id"]);
    let parsed_outcomes = parse_string_list_field_detailed(market, &["outcomes", "shortOutcomes"]);
    let parsed_token_ids =
        parse_string_list_field_detailed(market, &["clobTokenIds", "clob_token_ids"]);
    let mut start_date =
        first_string_field(market, &["startDateIso", "startDate", "eventStartTime"])
            .or(event_start);
    let mut end_date = first_string_field(
        market,
        &[
            "endDateIso",
            "endDate",
            "umaEndDateIso",
            "umaEndDate",
            "closedTime",
        ],
    )
    .or(event_end);
    let slug_timestamp = market_slug
        .as_deref()
        .and_then(btc_updown_slug_timestamp)
        .or_else(|| event_slug.as_deref().and_then(btc_updown_slug_timestamp));
    if let Some(timestamp) = slug_timestamp {
        start_date = Some(unix_seconds_to_rfc3339(timestamp));
        end_date = Some(unix_seconds_to_rfc3339(timestamp + FIVE_MINUTES_SECONDS));
    }
    let active = bool_field(market, "active");
    let closed = bool_field(market, "closed");
    let accepting_orders = bool_field(market, "acceptingOrders");
    let enable_order_book = bool_field(market, "enableOrderBook");
    let start_ms = slug_timestamp
        .map(|timestamp| i128::from(timestamp) * 1000)
        .or_else(|| start_date.as_deref().and_then(rfc3339_to_unix_ms));
    let end_ms = slug_timestamp
        .map(|timestamp| i128::from(timestamp + FIVE_MINUTES_SECONDS) * 1000)
        .or_else(|| end_date.as_deref().and_then(rfc3339_to_unix_ms));
    let now_ms = Some(now_ms);
    let seconds_remaining = end_ms
        .zip(now_ms)
        .and_then(|(end, now)| i64::try_from((end - now) / 1000).ok());
    let duration_minutes = start_ms
        .zip(end_ms)
        .map(|(start, end)| (end - start) as f64 / 60_000.0);

    let combined_text = format!(
        "{} {} {}",
        event_title.unwrap_or_default(),
        title.clone().unwrap_or_default(),
        market_slug.clone().unwrap_or_default()
    )
    .to_ascii_lowercase();

    let mut score = 0u8;
    let mut rejections = Vec::new();

    if combined_text.contains("btc") || combined_text.contains("bitcoin") {
        score = score.saturating_add(18);
    } else {
        rejections.push("BTC/Bitcoin ausente em event slug, market slug ou pergunta");
    }

    if duration_minutes.is_some_and(|duration| (4.0..=6.0).contains(&duration)) {
        score = score.saturating_add(14);
    } else {
        rejections.push("duracao fora da janela obrigatoria de 4 a 6 minutos");
    }

    if active != Some(false) && closed != Some(true) {
        score = score.saturating_add(14);
    } else {
        rejections.push("active=false ou closed=true");
    }

    if parsed_outcomes.values.len() == 2
        && (outcomes_are_up_down(&parsed_outcomes.values) || combined_text.contains("up or down"))
    {
        score = score.saturating_add(12);
    } else {
        rejections.push("outcomes ausentes, invalidos ou nao compativeis com Up/Down");
    }

    if condition_id
        .as_deref()
        .is_some_and(|value| !value.trim().is_empty())
        && parsed_token_ids.values.len() == 2
    {
        score = score.saturating_add(12);
    } else {
        rejections.push("conditionId ausente ou clobTokenIds nao possui exatamente 2 tokens");
    }

    if enable_order_book == Some(true) {
        score = score.saturating_add(10);
    } else {
        rejections.push("enableOrderBook diferente de true");
    }

    if seconds_remaining.is_some_and(|remaining| remaining > 0 && remaining <= 15 * 60) {
        score = score.saturating_add(8);
    } else {
        rejections.push("seconds_remaining ausente, expirado ou incoerente");
    }

    if accepting_orders == Some(true) {
        score = score.saturating_add(6);
    } else {
        rejections.push("acceptingOrders diferente de true");
    }

    if parsed_token_ids.parse_error.is_none() && parsed_outcomes.parse_error.is_none() {
        score = score.saturating_add(4);
    } else {
        rejections.push("erro de parse em clobTokenIds ou outcomes");
    }

    if number_field(market, &["orderPriceMinTickSize"]).is_some()
        && number_field(market, &["orderMinSize"]).is_some()
    {
        score = score.saturating_add(2);
    }

    let is_expired = seconds_remaining.is_some_and(|remaining| remaining <= 0);
    let is_future = start_ms.zip(now_ms).is_some_and(|(start, now)| start > now);
    let is_current = start_ms
        .zip(end_ms)
        .zip(now_ms)
        .is_some_and(|((start, end), now)| start <= now && end > now);
    let mandatory_valid = rejections.is_empty();
    let classification = if is_expired {
        CandidateClassification::MarketExpired
    } else if mandatory_valid && is_current && score >= 98 {
        CandidateClassification::CurrentMarketConfirmed
    } else if mandatory_valid && is_future {
        CandidateClassification::NextMarketCandidate
    } else if is_relevant_btc_candidate(&combined_text) || score > 0 {
        CandidateClassification::MarketDiscoveryUncertain
    } else {
        CandidateClassification::MarketNotFound
    };

    MarketCandidate {
        event_slug,
        market_slug,
        title,
        condition_id,
        token_ids: parsed_token_ids.values,
        outcomes: parsed_outcomes.values,
        start_date,
        end_date,
        seconds_remaining,
        duration_minutes,
        accepting_orders,
        enable_order_book,
        score,
        rejection_reason: if rejections.is_empty() {
            "aceito para classificacao temporal".to_string()
        } else {
            rejections.join("; ")
        },
        classification,
    }
}

fn build_market_discovery_snapshot(
    candidates: Vec<MarketCandidate>,
    latency_ms: u128,
    errors: Vec<String>,
) -> MarketDiscoverySnapshot {
    let current_candidates = candidates
        .iter()
        .filter(|candidate| {
            candidate.classification == CandidateClassification::CurrentMarketConfirmed
        })
        .collect::<Vec<_>>();

    let next_market = candidates
        .iter()
        .filter(|candidate| {
            candidate.classification == CandidateClassification::NextMarketCandidate
        })
        .min_by_key(|candidate| {
            candidate
                .start_date
                .as_deref()
                .and_then(rfc3339_to_unix_ms)
                .unwrap_or(i128::MAX)
        });

    if current_candidates.len() == 1 && current_candidates[0].score >= 98 {
        let current = current_candidates[0];
        return MarketDiscoverySnapshot {
            result: MarketDiscoveryResult::MarketFoundConfident,
            current_market_title: current.title.clone(),
            current_slug: current.market_slug.clone(),
            current_condition_id: current.condition_id.clone(),
            current_token_ids: current.token_ids.clone(),
            current_outcomes: current.outcomes.clone(),
            current_close_or_resolution_time: current.end_date.clone(),
            current_time_remaining_ms: current.seconds_remaining.map(|value| value * 1000),
            next_market_title: next_market.and_then(|candidate| candidate.title.clone()),
            next_slug: next_market.and_then(|candidate| candidate.market_slug.clone()),
            next_condition_id: next_market.and_then(|candidate| candidate.condition_id.clone()),
            next_token_ids: next_market
                .map(|candidate| candidate.token_ids.clone())
                .unwrap_or_default(),
            next_outcomes: next_market
                .map(|candidate| candidate.outcomes.clone())
                .unwrap_or_default(),
            next_close_or_resolution_time: next_market.and_then(|candidate| candidate.end_date.clone()),
            confidence_score: current.score,
            discovery_reason: "Mercado atual confirmado via Gamma /events por slug temporal BTC 5m, com janela real validada e politica PUBLIC_READ_ONLY preservada".to_string(),
            candidates: diagnostics_from_candidates(&candidates),
            source_status: SourceStatus::Ok,
            latency_ms: Some(latency_ms),
            error: if errors.is_empty() {
                None
            } else {
                Some(errors.join("; "))
            },
        };
    }

    let best = candidates.iter().max_by_key(|candidate| candidate.score);
    let reason = match current_candidates.len() {
        0 => "Nenhum mercado atual BTC Up/Down 5min passou todos os criterios temporais e estruturais",
        _ => "Multiplos mercados atuais concorrentes impedem selecao automatica",
    };

    MarketDiscoverySnapshot {
        result: if best.is_some() {
            MarketDiscoveryResult::MarketDiscoveryUncertain
        } else {
            MarketDiscoveryResult::MarketNotFound
        },
        current_market_title: None,
        current_slug: None,
        current_condition_id: None,
        current_token_ids: Vec::new(),
        current_outcomes: Vec::new(),
        current_close_or_resolution_time: None,
        current_time_remaining_ms: None,
        next_market_title: next_market.and_then(|candidate| candidate.title.clone()),
        next_slug: next_market.and_then(|candidate| candidate.market_slug.clone()),
        next_condition_id: next_market.and_then(|candidate| candidate.condition_id.clone()),
        next_token_ids: next_market
            .map(|candidate| candidate.token_ids.clone())
            .unwrap_or_default(),
        next_outcomes: next_market
            .map(|candidate| candidate.outcomes.clone())
            .unwrap_or_default(),
        next_close_or_resolution_time: next_market.and_then(|candidate| candidate.end_date.clone()),
        confidence_score: best.map(|candidate| candidate.score).unwrap_or_default(),
        discovery_reason: reason.to_string(),
        candidates: diagnostics_from_candidates(&candidates),
        source_status: SourceStatus::Ok,
        latency_ms: Some(latency_ms),
        error: if errors.is_empty() {
            None
        } else {
            Some(errors.join("; "))
        },
    }
}

fn diagnostics_from_candidates(candidates: &[MarketCandidate]) -> Vec<MarketCandidateDiagnostic> {
    candidates
        .iter()
        .filter(|candidate| candidate.score > 0)
        .take(12)
        .map(|candidate| MarketCandidateDiagnostic {
            event_slug: candidate.event_slug.clone(),
            market_slug: candidate.market_slug.clone(),
            title: candidate.title.clone(),
            start_date: candidate.start_date.clone(),
            end_date: candidate.end_date.clone(),
            seconds_remaining: candidate.seconds_remaining,
            duration_minutes: candidate.duration_minutes,
            accepting_orders: candidate.accepting_orders,
            enable_order_book: candidate.enable_order_book,
            condition_id_present: candidate
                .condition_id
                .as_deref()
                .is_some_and(|value| !value.trim().is_empty()),
            clob_token_ids_status: if candidate.token_ids.len() == 2 {
                format!("parseado: {}", display_vec(&candidate.token_ids))
            } else {
                format!("erro: {} tokens parseados", candidate.token_ids.len())
            },
            outcomes_status: if candidate.outcomes.len() == 2 {
                format!("parseado: {}", display_vec(&candidate.outcomes))
            } else {
                format!("erro: {} outcomes parseados", candidate.outcomes.len())
            },
            score: candidate.score,
            rejection_reason: candidate.rejection_reason.clone(),
            classification: candidate.classification,
        })
        .collect()
}

fn empty_candidate_diagnostic(
    classification: CandidateClassification,
    reason: &str,
) -> MarketCandidateDiagnostic {
    MarketCandidateDiagnostic {
        event_slug: None,
        market_slug: None,
        title: None,
        start_date: None,
        end_date: None,
        seconds_remaining: None,
        duration_minutes: None,
        accepting_orders: None,
        enable_order_book: None,
        condition_id_present: false,
        clob_token_ids_status: "INDISPONIVEL".to_string(),
        outcomes_status: "INDISPONIVEL".to_string(),
        score: 0,
        rejection_reason: reason.to_string(),
        classification,
    }
}

fn source_snapshot_from_value<T>(value: Option<T>, response: TimedJson) -> SourceSnapshot<T> {
    let source_status = if value.is_some() {
        SourceStatus::Ok
    } else {
        SourceStatus::InsufficientData
    };

    SourceSnapshot {
        value,
        source_status,
        latency_ms: Some(response.latency_ms),
        received_at_unix_ms: response.received_at_unix_ms,
        data_age_ms: Some(0),
        error: None,
    }
}

fn is_allowed_public_get_url(url: &str) -> bool {
    let allowed = url == BINANCE_TICKER_URL
        || url == BINANCE_ORDERBOOK_URL
        || url == GAMMA_EVENTS_DISCOVERY_URL
        || url.starts_with(GAMMA_EVENTS_BY_SLUG_URL)
        || url == CLOB_TIME_URL
        || url.starts_with(CLOB_BOOK_URL);

    let forbidden = url.contains("/data/orders")
        || url.contains("/trades")
        || url.contains("/order")
        || url.contains("/orders")
        || url.contains("/cancel")
        || url.contains("/relayer")
        || url.contains("relayer-v2")
        || url.contains("ws/user");

    allowed && !forbidden
}

fn redact_url_for_evidence(url: &str) -> String {
    if url.starts_with(CLOB_BOOK_URL) {
        return format!("{CLOB_BOOK_URL}<public_token_id>");
    }

    url.to_string()
}

fn btc_updown_slug_urls(now_seconds: i64) -> Vec<String> {
    let base = now_seconds - now_seconds.rem_euclid(FIVE_MINUTES_SECONDS);
    [
        -FIVE_MINUTES_SECONDS,
        0,
        FIVE_MINUTES_SECONDS,
        FIVE_MINUTES_SECONDS * 2,
    ]
    .into_iter()
    .map(|offset| {
        format!(
            "{GAMMA_EVENTS_BY_SLUG_URL}{BTC_UPDOWN_5M_SLUG_PREFIX}{}",
            base + offset
        )
    })
    .collect()
}

fn unix_ms_now() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis())
        .unwrap_or_default()
}

fn unix_seconds_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|duration| i64::try_from(duration.as_secs()).ok())
        .unwrap_or_default()
}

fn first_level_value(value: &Value, side: &str) -> Option<String> {
    value
        .get(side)
        .and_then(Value::as_array)
        .and_then(|levels| levels.first())
        .and_then(Value::as_array)
        .and_then(|level| level.first())
        .and_then(Value::as_str)
        .map(str::to_string)
}

#[derive(Clone, Copy)]
enum BookSide {
    Bid,
    Ask,
}

fn best_book_price(levels: &[Value], side: BookSide) -> Option<String> {
    let mut prices = levels
        .iter()
        .filter_map(|level| level.get("price").and_then(Value::as_str))
        .filter_map(parse_decimal)
        .collect::<Vec<_>>();

    if prices.is_empty() {
        return None;
    }

    prices.sort_by(|left, right| left.total_cmp(right));
    let value = match side {
        BookSide::Bid => prices.last().copied(),
        BookSide::Ask => prices.first().copied(),
    }?;

    Some(format!("{value:.4}"))
}

fn decimal_spread(left: Option<&str>, right: Option<&str>) -> Option<String> {
    let bid = left.and_then(parse_decimal)?;
    let ask = right.and_then(parse_decimal)?;
    Some(format!("{:.4}", ask - bid))
}

fn decimal_mid(bid: Option<&str>, ask: Option<&str>) -> Option<String> {
    let bid = bid.and_then(parse_decimal)?;
    let ask = ask.and_then(parse_decimal)?;
    Some(format!("{:.4}", (bid + ask) / 2.0))
}

fn parse_decimal(value: &str) -> Option<f64> {
    value
        .parse::<f64>()
        .ok()
        .filter(|number| number.is_finite())
}

fn json_string(value: &Value, field: &str) -> Option<String> {
    match value.get(field)? {
        Value::String(text) => Some(text.clone()),
        Value::Number(number) => Some(number.to_string()),
        _ => None,
    }
}

fn first_string_field(value: &Value, fields: &[&str]) -> Option<String> {
    fields.iter().find_map(|field| json_string(value, field))
}

fn bool_field(value: &Value, field: &str) -> Option<bool> {
    value.get(field).and_then(Value::as_bool)
}

fn number_field(value: &Value, fields: &[&str]) -> Option<f64> {
    fields.iter().find_map(|field| match value.get(*field)? {
        Value::Number(number) => number.as_f64(),
        Value::String(text) => parse_decimal(text),
        _ => None,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ParsedStringList {
    values: Vec<String>,
    parse_error: Option<String>,
}

fn parse_string_list_field_detailed(value: &Value, fields: &[&str]) -> ParsedStringList {
    fields
        .iter()
        .find_map(|field| value.get(*field).map(parse_string_list))
        .unwrap_or_else(|| ParsedStringList {
            values: Vec::new(),
            parse_error: Some("campo ausente".to_string()),
        })
}

fn parse_string_list(value: &Value) -> ParsedStringList {
    match value {
        Value::Array(items) => ParsedStringList {
            values: items
                .iter()
                .filter_map(|item| item.as_str().map(str::to_string))
                .collect(),
            parse_error: None,
        },
        Value::String(text) => {
            let parsed = serde_json::from_str::<Value>(text).ok();
            match parsed {
                Some(Value::Array(items)) => ParsedStringList {
                    values: items
                        .iter()
                        .filter_map(|item| item.as_str().map(str::to_string))
                        .collect(),
                    parse_error: None,
                },
                _ => ParsedStringList {
                    values: Vec::new(),
                    parse_error: Some("string JSON invalida".to_string()),
                },
            }
        }
        _ => ParsedStringList {
            values: Vec::new(),
            parse_error: Some("tipo nao suportado".to_string()),
        },
    }
}

fn outcomes_are_up_down(outcomes: &[String]) -> bool {
    let joined = outcomes.join(" ").to_ascii_lowercase();
    (joined.contains("up") && joined.contains("down"))
        || (joined.contains("yes") && joined.contains("no"))
}

fn is_relevant_btc_candidate(value: &str) -> bool {
    value.contains("btc") || value.contains("bitcoin")
}

fn btc_updown_slug_timestamp(slug: &str) -> Option<i64> {
    slug.strip_prefix(BTC_UPDOWN_5M_SLUG_PREFIX)?
        .parse::<i64>()
        .ok()
}

fn unix_seconds_to_rfc3339(value: i64) -> String {
    DateTime::from_timestamp(value, 0)
        .map(|timestamp| timestamp.to_rfc3339())
        .unwrap_or_else(|| value.to_string())
}

fn rfc3339_to_unix_ms(value: &str) -> Option<i128> {
    DateTime::parse_from_rfc3339(value)
        .ok()
        .map(|timestamp| i128::from(timestamp.timestamp_millis()))
}

fn parse_unix_timestamp_to_age_ms(value: &str) -> Option<u128> {
    let timestamp = value.parse::<u128>().ok()?;
    let timestamp_ms = if timestamp < 10_000_000_000 {
        timestamp * 1000
    } else {
        timestamp
    };
    unix_ms_now().checked_sub(timestamp_ms)
}

fn display_option(value: Option<&str>) -> &str {
    value.unwrap_or("INDISPONIVEL")
}

fn display_u128(value: Option<u128>) -> String {
    value
        .map(|number| number.to_string())
        .unwrap_or_else(|| "INDISPONIVEL".to_string())
}

fn display_i64(value: Option<i64>) -> String {
    value
        .map(|number| number.to_string())
        .unwrap_or_else(|| "INDISPONIVEL".to_string())
}

fn display_f64(value: Option<f64>) -> String {
    value
        .map(|number| format!("{number:.2}"))
        .unwrap_or_else(|| "INDISPONIVEL".to_string())
}

fn display_bool(value: Option<bool>) -> &'static str {
    match value {
        Some(true) => "true",
        Some(false) => "false",
        None => "INDISPONIVEL",
    }
}

fn display_vec(values: &[String]) -> String {
    if values.is_empty() {
        return "INDISPONIVEL".to_string();
    }

    values.join(", ")
}

fn abbreviate(value: &str) -> String {
    if value.len() <= 16 {
        return value.to_string();
    }

    format!("{}...{}", &value[..8], &value[value.len() - 6..])
}

fn active(value: bool) -> &'static str {
    if value {
        "ATIVO"
    } else {
        "INATIVO"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn blocks_private_or_mutable_urls() {
        assert!(is_allowed_public_get_url(BINANCE_TICKER_URL));
        assert!(is_allowed_public_get_url(&format!("{CLOB_BOOK_URL}123")));
        assert!(!is_allowed_public_get_url(
            "https://clob.polymarket.com/data/orders"
        ));
        assert!(!is_allowed_public_get_url(
            "https://clob.polymarket.com/trades"
        ));
        assert!(!is_allowed_public_get_url(
            "https://clob.polymarket.com/order"
        ));
    }

    #[test]
    fn parses_gamma_json_string_lists() {
        let market = json!({
            "outcomes": "[\"Up\", \"Down\"]",
            "clobTokenIds": "[\"1\", \"2\"]"
        });

        assert_eq!(
            parse_string_list_field_detailed(&market, &["outcomes"]).values,
            vec!["Up".to_string(), "Down".to_string()]
        );
        assert_eq!(
            parse_string_list_field_detailed(&market, &["clobTokenIds"]).values,
            vec!["1".to_string(), "2".to_string()]
        );
    }

    #[test]
    fn confirms_current_btc_up_down_candidate_with_temporal_window() {
        let now_ms = i128::try_from(unix_ms_now()).expect("local time should fit");
        let start = DateTime::from_timestamp_millis((now_ms - 60_000) as i64)
            .expect("valid start timestamp")
            .to_rfc3339();
        let end = DateTime::from_timestamp_millis((now_ms + 240_000) as i64)
            .expect("valid end timestamp")
            .to_rfc3339();
        let market = json!({
            "question": "Bitcoin Up or Down - 5m",
            "slug": "btc-up-down-5m",
            "conditionId": "0xabc",
            "outcomes": "[\"Up\", \"Down\"]",
            "clobTokenIds": "[\"1\", \"2\"]",
            "active": true,
            "closed": false,
            "acceptingOrders": true,
            "enableOrderBook": true,
            "orderPriceMinTickSize": 0.01,
            "orderMinSize": 1.0,
            "startDateIso": start,
            "endDateIso": end
        });

        let candidate = score_event_market_candidate(
            Some("btc-updown-5m-test".to_string()),
            Some("BTC para cima ou para baixo 5m".to_string()),
            None,
            None,
            &market,
            now_ms,
        );

        assert_eq!(candidate.score, 100);
        assert_eq!(
            candidate.classification,
            CandidateClassification::CurrentMarketConfirmed
        );
        assert_eq!(candidate.token_ids, vec!["1".to_string(), "2".to_string()]);
    }

    #[test]
    fn classifies_beat_capture_window_at_458() {
        assert_eq!(
            classify_beat_window(BEAT_TARGET_REMAINING_MS + BEAT_CAPTURE_TOLERANCE_MS + 1),
            BeatWindowPosition::Waiting
        );
        assert_eq!(
            classify_beat_window(BEAT_TARGET_REMAINING_MS),
            BeatWindowPosition::Capture
        );
        assert_eq!(
            classify_beat_window(BEAT_TARGET_REMAINING_MS - BEAT_CAPTURE_TOLERANCE_MS - 1),
            BeatWindowPosition::Missed
        );
    }

    #[test]
    fn renders_blockers_and_no_trading_flags() {
        let snapshot = CockpitVisualSnapshot {
            created_at_unix_ms: 1,
            visual_state: VisualState::BlockedSafe,
            binance: BinanceVisualSnapshot {
                symbol: "BTCUSDT".to_string(),
                price: SourceSnapshot {
                    value: Some("100.00".to_string()),
                    source_status: SourceStatus::Ok,
                    latency_ms: Some(10),
                    received_at_unix_ms: 1,
                    data_age_ms: Some(0),
                    error: None,
                },
                best_bid: Some("99.00".to_string()),
                best_ask: Some("101.00".to_string()),
                spread: Some("2.0000".to_string()),
                orderbook_status: SourceStatus::Ok,
                orderbook_latency_ms: Some(10),
                orderbook_error: None,
            },
            polymarket_time: SourceSnapshot {
                value: Some("1".to_string()),
                source_status: SourceStatus::Ok,
                latency_ms: Some(10),
                received_at_unix_ms: 1,
                data_age_ms: Some(0),
                error: None,
            },
            market_discovery: MarketDiscoverySnapshot {
                result: MarketDiscoveryResult::MarketDiscoveryUncertain,
                current_market_title: None,
                current_slug: None,
                current_condition_id: None,
                current_token_ids: Vec::new(),
                current_outcomes: Vec::new(),
                current_close_or_resolution_time: None,
                current_time_remaining_ms: None,
                next_market_title: None,
                next_slug: None,
                next_condition_id: None,
                next_token_ids: Vec::new(),
                next_outcomes: Vec::new(),
                next_close_or_resolution_time: None,
                confidence_score: 0,
                discovery_reason: "teste".to_string(),
                candidates: Vec::new(),
                source_status: SourceStatus::Ok,
                latency_ms: Some(10),
                error: None,
            },
            orderbooks: Vec::new(),
            beat: beat_snapshot(
                BeatStatus::BeatWaitingMarket,
                "teste",
                &MarketDiscoverySnapshot {
                    result: MarketDiscoveryResult::MarketDiscoveryUncertain,
                    current_market_title: None,
                    current_slug: None,
                    current_condition_id: None,
                    current_token_ids: Vec::new(),
                    current_outcomes: Vec::new(),
                    current_close_or_resolution_time: None,
                    current_time_remaining_ms: None,
                    next_market_title: None,
                    next_slug: None,
                    next_condition_id: None,
                    next_token_ids: Vec::new(),
                    next_outcomes: Vec::new(),
                    next_close_or_resolution_time: None,
                    confidence_score: 0,
                    discovery_reason: "teste".to_string(),
                    candidates: Vec::new(),
                    source_status: SourceStatus::Ok,
                    latency_ms: Some(10),
                    error: None,
                },
            ),
            computed_metrics: unavailable_metrics("teste"),
            blockers: BlockerStatusSnapshot::active(),
            data_quality: DataQualitySnapshot::public_read_only(),
            security: SecurityEvidence {
                env_read: false,
                credentials_used: false,
                private_key_used: false,
                authenticated_header_used: false,
                private_endpoint_called: false,
                mutable_endpoint_called: false,
                endpoints_called: Vec::new(),
            },
        };

        let rendered = render_cockpit_snapshot(&snapshot);

        assert!(rendered.contains("AUTH-BLOCKER-001=ATIVO"));
        assert!(rendered.contains("is_tradable=false"));
        assert!(rendered.contains("can_send_orders=false"));
        assert!(rendered.contains("chamada_mutavel=false"));

        let visual = render_visual_dashboard(
            &snapshot,
            1,
            100,
            1_000,
            PostBeatSeriesStatus::SeriesWaitingBeat,
            &[],
        );
        assert!(visual.contains("FASE 30"));
        assert!(visual.contains("VISUAL LOCAL PUBLIC_READ_ONLY"));
        assert!(visual.contains("signal_operacional=NAO_GERADO_PUBLIC_READ_ONLY"));
        assert!(visual.contains("ORDEM_REAL=ATIVO"));
        assert!(visual.contains("LIVE_TRADING=ATIVO"));
    }

    #[test]
    fn summarizes_post_beat_public_series() {
        let samples = vec![
            PostBeatSample {
                sample_index: 1,
                slug: "btc-updown-5m-test".to_string(),
                condition_id: "0xabc".to_string(),
                up_token_id: "1".to_string(),
                down_token_id: "2".to_string(),
                outcomes: vec!["Up".to_string(), "Down".to_string()],
                captured_at_unix_ms: 1,
                remaining_ms: Some(299_000),
                binance_price: Some("100.0000".to_string()),
                binance_delta_from_beat: Some("0.0000".to_string()),
                binance_direction_from_beat: BinanceMoveDirection::Flat,
                up_bid: Some("0.5000".to_string()),
                up_ask: Some("0.5100".to_string()),
                up_mid: Some("0.5050".to_string()),
                up_delta_from_beat: Some("0.0000".to_string()),
                up_depth_bids: 10,
                up_depth_asks: 10,
                down_bid: Some("0.4900".to_string()),
                down_ask: Some("0.5000".to_string()),
                down_mid: Some("0.4950".to_string()),
                down_delta_from_beat: Some("0.0000".to_string()),
                down_depth_bids: 10,
                down_depth_asks: 10,
                polymarket_reaction_direction: PolymarketReactionDirection::Flat,
                binance_move_abs: Some("0.0000".to_string()),
                polymarket_up_move_abs: Some("0.0000".to_string()),
                polymarket_down_move_abs: Some("0.0000".to_string()),
                divergence_status: ObservationalDivergenceStatus::Aligned,
                divergence_reason: "observacional: teste sem sinal operacional".to_string(),
                polymarket_btc_reference_price: None,
                polymarket_btc_reference_status: "NOT_PUBLICLY_AVAILABLE".to_string(),
                binance_latency_ms: Some(10),
                polymarket_book_latency_ms: Some(20),
                source_status: SourceStatus::Ok,
                sample_status: PostBeatSampleStatus::SampleOk,
            },
            PostBeatSample {
                sample_index: 2,
                slug: "btc-updown-5m-test".to_string(),
                condition_id: "0xabc".to_string(),
                up_token_id: "1".to_string(),
                down_token_id: "2".to_string(),
                outcomes: vec!["Up".to_string(), "Down".to_string()],
                captured_at_unix_ms: 2,
                remaining_ms: Some(298_000),
                binance_price: Some("103.0000".to_string()),
                binance_delta_from_beat: Some("3.0000".to_string()),
                binance_direction_from_beat: BinanceMoveDirection::Up,
                up_bid: Some("0.5200".to_string()),
                up_ask: Some("0.5300".to_string()),
                up_mid: Some("0.5250".to_string()),
                up_delta_from_beat: Some("0.0200".to_string()),
                up_depth_bids: 12,
                up_depth_asks: 8,
                down_bid: Some("0.4700".to_string()),
                down_ask: Some("0.4800".to_string()),
                down_mid: Some("0.4750".to_string()),
                down_delta_from_beat: Some("-0.0200".to_string()),
                down_depth_bids: 8,
                down_depth_asks: 12,
                polymarket_reaction_direction: PolymarketReactionDirection::UpRepriced,
                binance_move_abs: Some("3.0000".to_string()),
                polymarket_up_move_abs: Some("0.0200".to_string()),
                polymarket_down_move_abs: Some("0.0200".to_string()),
                divergence_status: ObservationalDivergenceStatus::Aligned,
                divergence_reason: "observacional: teste sem sinal operacional".to_string(),
                polymarket_btc_reference_price: None,
                polymarket_btc_reference_status: "NOT_PUBLICLY_AVAILABLE".to_string(),
                binance_latency_ms: Some(11),
                polymarket_book_latency_ms: Some(21),
                source_status: SourceStatus::Ok,
                sample_status: PostBeatSampleStatus::SampleOk,
            },
        ];

        let summary = summarize_post_beat_series(&samples);

        assert_eq!(summary.samples_count, 2);
        assert_eq!(summary.first_binance_delta.as_deref(), Some("0.0000"));
        assert_eq!(summary.last_binance_delta.as_deref(), Some("3.0000"));
        assert_eq!(summary.max_binance_delta.as_deref(), Some("3.0000"));
        assert_eq!(summary.min_binance_delta.as_deref(), Some("0.0000"));
        assert_eq!(summary.last_up_delta.as_deref(), Some("0.0200"));
        assert_eq!(summary.last_down_delta.as_deref(), Some("-0.0200"));
        assert_eq!(
            summary.last_binance_direction,
            Some(BinanceMoveDirection::Up)
        );
        assert_eq!(
            summary.last_polymarket_reaction_direction,
            Some(PolymarketReactionDirection::UpRepriced)
        );
        assert_eq!(
            summary.last_divergence_status,
            Some(ObservationalDivergenceStatus::Aligned)
        );
    }

    #[test]
    fn classifies_observational_divergence_without_signal() {
        let (status, reason) = classify_observational_divergence(
            BinanceMoveDirection::Up,
            PolymarketReactionDirection::Flat,
            Some("3.0000"),
            Some("0.0000"),
            Some("0.0000"),
        );

        assert_eq!(
            status,
            ObservationalDivergenceStatus::BinanceMovedPolyLagging
        );
        assert!(reason.contains("observacional"));
        assert!(reason.contains("sem entrada"));
    }

    #[test]
    fn calculates_public_series_metrics_without_operational_signal() {
        let samples = vec![
            PostBeatSample {
                sample_index: 1,
                slug: "btc-updown-5m-test".to_string(),
                condition_id: "0xabc".to_string(),
                up_token_id: "1".to_string(),
                down_token_id: "2".to_string(),
                outcomes: vec!["Up".to_string(), "Down".to_string()],
                captured_at_unix_ms: 1_000,
                remaining_ms: Some(299_000),
                binance_price: Some("100.0000".to_string()),
                binance_delta_from_beat: Some("0.0000".to_string()),
                binance_direction_from_beat: BinanceMoveDirection::Flat,
                up_bid: Some("0.5000".to_string()),
                up_ask: Some("0.5100".to_string()),
                up_mid: Some("0.5050".to_string()),
                up_delta_from_beat: Some("0.0000".to_string()),
                up_depth_bids: 10,
                up_depth_asks: 10,
                down_bid: Some("0.4900".to_string()),
                down_ask: Some("0.5000".to_string()),
                down_mid: Some("0.4950".to_string()),
                down_delta_from_beat: Some("0.0000".to_string()),
                down_depth_bids: 10,
                down_depth_asks: 10,
                polymarket_reaction_direction: PolymarketReactionDirection::Flat,
                binance_move_abs: Some("0.0000".to_string()),
                polymarket_up_move_abs: Some("0.0000".to_string()),
                polymarket_down_move_abs: Some("0.0000".to_string()),
                divergence_status: ObservationalDivergenceStatus::Aligned,
                divergence_reason: "observacional: teste sem sinal operacional".to_string(),
                polymarket_btc_reference_price: None,
                polymarket_btc_reference_status: "NOT_PUBLICLY_AVAILABLE".to_string(),
                binance_latency_ms: Some(10),
                polymarket_book_latency_ms: Some(20),
                source_status: SourceStatus::Ok,
                sample_status: PostBeatSampleStatus::SampleOk,
            },
            PostBeatSample {
                sample_index: 2,
                slug: "btc-updown-5m-test".to_string(),
                condition_id: "0xabc".to_string(),
                up_token_id: "1".to_string(),
                down_token_id: "2".to_string(),
                outcomes: vec!["Up".to_string(), "Down".to_string()],
                captured_at_unix_ms: 2_000,
                remaining_ms: Some(298_000),
                binance_price: Some("102.0000".to_string()),
                binance_delta_from_beat: Some("2.0000".to_string()),
                binance_direction_from_beat: BinanceMoveDirection::Up,
                up_bid: Some("0.5200".to_string()),
                up_ask: Some("0.5300".to_string()),
                up_mid: Some("0.5250".to_string()),
                up_delta_from_beat: Some("0.0200".to_string()),
                up_depth_bids: 12,
                up_depth_asks: 8,
                down_bid: Some("0.4700".to_string()),
                down_ask: Some("0.4800".to_string()),
                down_mid: Some("0.4750".to_string()),
                down_delta_from_beat: Some("-0.0200".to_string()),
                down_depth_bids: 8,
                down_depth_asks: 12,
                polymarket_reaction_direction: PolymarketReactionDirection::UpRepriced,
                binance_move_abs: Some("2.0000".to_string()),
                polymarket_up_move_abs: Some("0.0200".to_string()),
                polymarket_down_move_abs: Some("0.0200".to_string()),
                divergence_status: ObservationalDivergenceStatus::Aligned,
                divergence_reason: "observacional: teste sem sinal operacional".to_string(),
                polymarket_btc_reference_price: None,
                polymarket_btc_reference_status: "NOT_PUBLICLY_AVAILABLE".to_string(),
                binance_latency_ms: Some(11),
                polymarket_book_latency_ms: Some(21),
                source_status: SourceStatus::Ok,
                sample_status: PostBeatSampleStatus::SampleOk,
            },
            PostBeatSample {
                sample_index: 3,
                slug: "btc-updown-5m-test".to_string(),
                condition_id: "0xabc".to_string(),
                up_token_id: "1".to_string(),
                down_token_id: "2".to_string(),
                outcomes: vec!["Up".to_string(), "Down".to_string()],
                captured_at_unix_ms: 3_000,
                remaining_ms: Some(297_000),
                binance_price: Some("103.0000".to_string()),
                binance_delta_from_beat: Some("3.0000".to_string()),
                binance_direction_from_beat: BinanceMoveDirection::Up,
                up_bid: Some("0.5300".to_string()),
                up_ask: Some("0.5400".to_string()),
                up_mid: Some("0.5350".to_string()),
                up_delta_from_beat: Some("0.0300".to_string()),
                up_depth_bids: 13,
                up_depth_asks: 7,
                down_bid: Some("0.4600".to_string()),
                down_ask: Some("0.4700".to_string()),
                down_mid: Some("0.4650".to_string()),
                down_delta_from_beat: Some("-0.0300".to_string()),
                down_depth_bids: 7,
                down_depth_asks: 13,
                polymarket_reaction_direction: PolymarketReactionDirection::UpRepriced,
                binance_move_abs: Some("3.0000".to_string()),
                polymarket_up_move_abs: Some("0.0300".to_string()),
                polymarket_down_move_abs: Some("0.0300".to_string()),
                divergence_status: ObservationalDivergenceStatus::Aligned,
                divergence_reason: "observacional: teste sem sinal operacional".to_string(),
                polymarket_btc_reference_price: None,
                polymarket_btc_reference_status: "NOT_PUBLICLY_AVAILABLE".to_string(),
                binance_latency_ms: Some(12),
                polymarket_book_latency_ms: Some(22),
                source_status: SourceStatus::Ok,
                sample_status: PostBeatSampleStatus::SampleOk,
            },
        ];

        let metrics = calculate_public_series_metrics(&samples);

        assert_eq!(metrics.sample_count, 3);
        assert!(metrics.binance_volatility_stddev.is_some());
        assert_eq!(metrics.cvd_value, None);
        assert!(metrics
            .cvd_status
            .contains("CVD_PUBLIC_INSUFFICIENT_SOURCE"));
        assert!(metrics.ofi_value.is_some());

        let rendered =
            render_post_beat_series_summary(PostBeatSeriesStatus::SeriesCompleted, &samples);
        assert!(rendered.contains("[METRICAS PUBLICAS SOBRE SERIE POS-BEAT]"));
        assert!(rendered.contains("signal_operacional=NAO_GERADO_PUBLIC_READ_ONLY"));
    }
}
