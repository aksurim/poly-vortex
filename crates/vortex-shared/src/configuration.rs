use crate::feature_flags::{
    ensure_feature_flags_allowed, FeatureFlagAuthorization, FeatureFlagValues,
    FeatureFlagViolation, FeatureFlags,
};
use crate::operational_mode::{OperationalMode, OperationalModeParseError};
use core::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BotConfig {
    pub bot_id: BotId,
    pub operational_mode: OperationalMode,
    pub feature_flags: FeatureFlags,
    pub risk_limits: RiskLimits,
    pub thresholds: DecisionThresholds,
    pub endpoints: EndpointConfig,
    pub bot_parameters: BotParameters,
}

impl BotConfig {
    pub fn validate(
        raw: RawBotConfig,
        authorization: FeatureFlagAuthorization,
    ) -> Result<Self, ConfigError> {
        let bot_id = BotId::new(require(raw.bot_id, ConfigField::BotId)?)?;
        let mode_value = require(raw.operational_mode, ConfigField::OperationalMode)?;
        let operational_mode = mode_value
            .parse::<OperationalMode>()
            .map_err(ConfigError::OperationalMode)?;
        let feature_flags = FeatureFlags::from_optional_values(raw.feature_flags);

        ensure_feature_flags_allowed(operational_mode, feature_flags, authorization)
            .map_err(ConfigError::FeatureFlags)?;

        Ok(Self {
            bot_id,
            operational_mode,
            feature_flags,
            risk_limits: RiskLimits::validate(require(raw.risk_limits, ConfigField::RiskLimits)?)?,
            thresholds: DecisionThresholds::validate(require(
                raw.thresholds,
                ConfigField::Thresholds,
            )?)?,
            endpoints: EndpointConfig::validate(require(raw.endpoints, ConfigField::Endpoints)?)?,
            bot_parameters: BotParameters::validate(require(
                raw.bot_parameters,
                ConfigField::BotParameters,
            )?)?,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RawBotConfig {
    pub bot_id: Option<String>,
    pub operational_mode: Option<String>,
    pub feature_flags: FeatureFlagValues,
    pub risk_limits: Option<RawRiskLimits>,
    pub thresholds: Option<RawDecisionThresholds>,
    pub endpoints: Option<RawEndpointConfig>,
    pub bot_parameters: Option<RawBotParameters>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BotId(String);

impl BotId {
    pub fn new(value: String) -> Result<Self, ConfigError> {
        if value.trim().is_empty() {
            return Err(ConfigError::Empty(ConfigField::BotId));
        }

        Ok(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RiskLimits {
    pub max_position_size_micros: u64,
    pub max_daily_loss_micros: u64,
    pub max_trades: u32,
    pub latency_limit_ms: u32,
}

impl RiskLimits {
    const MAX_LATENCY_LIMIT_MS: u32 = 60_000;

    pub fn validate(raw: RawRiskLimits) -> Result<Self, ConfigError> {
        let max_position_size_micros =
            require_positive_u64(raw.max_position_size_micros, ConfigField::MaxPositionSize)?;
        let max_daily_loss_micros =
            require_positive_u64(raw.max_daily_loss_micros, ConfigField::MaxDailyLoss)?;
        let max_trades = require_positive_u32(raw.max_trades, ConfigField::MaxTrades)?;
        let latency_limit_ms =
            require_positive_u32(raw.latency_limit_ms, ConfigField::LatencyLimit)?;

        if latency_limit_ms > Self::MAX_LATENCY_LIMIT_MS {
            return Err(ConfigError::OutOfRange(ConfigField::LatencyLimit));
        }

        Ok(Self {
            max_position_size_micros,
            max_daily_loss_micros,
            max_trades,
            latency_limit_ms,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RawRiskLimits {
    pub max_position_size_micros: Option<u64>,
    pub max_daily_loss_micros: Option<u64>,
    pub max_trades: Option<u32>,
    pub latency_limit_ms: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DecisionThresholds {
    pub imbalance_threshold_bps: u32,
    pub delta_threshold_bps: u32,
    pub volatility_window_size: u32,
}

impl DecisionThresholds {
    const MAX_THRESHOLD_BPS: u32 = 10_000;
    const MAX_VOLATILITY_WINDOW_SIZE: u32 = 1_000_000;

    pub fn validate(raw: RawDecisionThresholds) -> Result<Self, ConfigError> {
        let imbalance_threshold_bps =
            require_positive_u32(raw.imbalance_threshold_bps, ConfigField::ImbalanceThreshold)?;
        let delta_threshold_bps =
            require_positive_u32(raw.delta_threshold_bps, ConfigField::DeltaThreshold)?;
        let volatility_window_size =
            require_positive_u32(raw.volatility_window_size, ConfigField::VolatilityWindow)?;

        if imbalance_threshold_bps > Self::MAX_THRESHOLD_BPS {
            return Err(ConfigError::OutOfRange(ConfigField::ImbalanceThreshold));
        }

        if delta_threshold_bps > Self::MAX_THRESHOLD_BPS {
            return Err(ConfigError::OutOfRange(ConfigField::DeltaThreshold));
        }

        if volatility_window_size > Self::MAX_VOLATILITY_WINDOW_SIZE {
            return Err(ConfigError::OutOfRange(ConfigField::VolatilityWindow));
        }

        Ok(Self {
            imbalance_threshold_bps,
            delta_threshold_bps,
            volatility_window_size,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RawDecisionThresholds {
    pub imbalance_threshold_bps: Option<u32>,
    pub delta_threshold_bps: Option<u32>,
    pub volatility_window_size: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EndpointConfig {
    pub binance_ws_url: String,
    pub polymarket_clob_url: String,
    pub polymarket_ws_url: String,
}

impl EndpointConfig {
    pub fn validate(raw: RawEndpointConfig) -> Result<Self, ConfigError> {
        let binance_ws_url =
            require_endpoint(raw.binance_ws_url, ConfigField::BinanceWsUrl, "wss://")?;
        let polymarket_clob_url = require_endpoint(
            raw.polymarket_clob_url,
            ConfigField::PolymarketClobUrl,
            "https://",
        )?;
        let polymarket_ws_url = require_endpoint(
            raw.polymarket_ws_url,
            ConfigField::PolymarketWsUrl,
            "wss://",
        )?;

        Ok(Self {
            binance_ws_url,
            polymarket_clob_url,
            polymarket_ws_url,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RawEndpointConfig {
    pub binance_ws_url: Option<String>,
    pub polymarket_clob_url: Option<String>,
    pub polymarket_ws_url: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BotParameters {
    pub market_refresh_interval_ms: u32,
    pub decision_window_size: u32,
}

impl BotParameters {
    const MAX_MARKET_REFRESH_INTERVAL_MS: u32 = 60_000;
    const MAX_DECISION_WINDOW_SIZE: u32 = 1_000_000;

    pub fn validate(raw: RawBotParameters) -> Result<Self, ConfigError> {
        let market_refresh_interval_ms = require_positive_u32(
            raw.market_refresh_interval_ms,
            ConfigField::MarketRefreshInterval,
        )?;
        let decision_window_size =
            require_positive_u32(raw.decision_window_size, ConfigField::DecisionWindow)?;

        if market_refresh_interval_ms > Self::MAX_MARKET_REFRESH_INTERVAL_MS {
            return Err(ConfigError::OutOfRange(ConfigField::MarketRefreshInterval));
        }

        if decision_window_size > Self::MAX_DECISION_WINDOW_SIZE {
            return Err(ConfigError::OutOfRange(ConfigField::DecisionWindow));
        }

        Ok(Self {
            market_refresh_interval_ms,
            decision_window_size,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RawBotParameters {
    pub market_refresh_interval_ms: Option<u32>,
    pub decision_window_size: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfigField {
    BotId,
    OperationalMode,
    RiskLimits,
    Thresholds,
    Endpoints,
    BotParameters,
    MaxPositionSize,
    MaxDailyLoss,
    MaxTrades,
    LatencyLimit,
    ImbalanceThreshold,
    DeltaThreshold,
    VolatilityWindow,
    BinanceWsUrl,
    PolymarketClobUrl,
    PolymarketWsUrl,
    MarketRefreshInterval,
    DecisionWindow,
}

impl fmt::Display for ConfigField {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::BotId => "bot_id",
            Self::OperationalMode => "operational_mode",
            Self::RiskLimits => "risk_limits",
            Self::Thresholds => "thresholds",
            Self::Endpoints => "endpoints",
            Self::BotParameters => "bot_parameters",
            Self::MaxPositionSize => "max_position_size",
            Self::MaxDailyLoss => "max_daily_loss",
            Self::MaxTrades => "max_trades",
            Self::LatencyLimit => "latency_limit",
            Self::ImbalanceThreshold => "imbalance_threshold",
            Self::DeltaThreshold => "delta_threshold",
            Self::VolatilityWindow => "volatility_window",
            Self::BinanceWsUrl => "binance_ws_url",
            Self::PolymarketClobUrl => "polymarket_clob_url",
            Self::PolymarketWsUrl => "polymarket_ws_url",
            Self::MarketRefreshInterval => "market_refresh_interval",
            Self::DecisionWindow => "decision_window",
        };

        formatter.write_str(message)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfigError {
    Missing(ConfigField),
    Empty(ConfigField),
    NotPositive(ConfigField),
    OutOfRange(ConfigField),
    InvalidEndpointScheme(ConfigField),
    OperationalMode(OperationalModeParseError),
    FeatureFlags(FeatureFlagViolation),
}

impl fmt::Display for ConfigError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing(field) => write!(formatter, "missing required config field: {field}"),
            Self::Empty(field) => write!(formatter, "empty config field: {field}"),
            Self::NotPositive(field) => write!(formatter, "config field must be positive: {field}"),
            Self::OutOfRange(field) => write!(formatter, "config field is out of range: {field}"),
            Self::InvalidEndpointScheme(field) => {
                write!(
                    formatter,
                    "invalid endpoint scheme for config field: {field}"
                )
            }
            Self::OperationalMode(error) => write!(formatter, "{error}"),
            Self::FeatureFlags(error) => write!(formatter, "{error}"),
        }
    }
}

impl core::error::Error for ConfigError {}

fn require<T>(value: Option<T>, field: ConfigField) -> Result<T, ConfigError> {
    value.ok_or(ConfigError::Missing(field))
}

fn require_positive_u64(value: Option<u64>, field: ConfigField) -> Result<u64, ConfigError> {
    let value = require(value, field)?;

    if value == 0 {
        return Err(ConfigError::NotPositive(field));
    }

    Ok(value)
}

fn require_positive_u32(value: Option<u32>, field: ConfigField) -> Result<u32, ConfigError> {
    let value = require(value, field)?;

    if value == 0 {
        return Err(ConfigError::NotPositive(field));
    }

    Ok(value)
}

fn require_endpoint(
    value: Option<String>,
    field: ConfigField,
    required_scheme: &str,
) -> Result<String, ConfigError> {
    let value = require(value, field)?;

    if value.trim().is_empty() {
        return Err(ConfigError::Empty(field));
    }

    if !value.starts_with(required_scheme) {
        return Err(ConfigError::InvalidEndpointScheme(field));
    }

    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::{
        BotConfig, ConfigError, ConfigField, RawBotConfig, RawBotParameters, RawDecisionThresholds,
        RawEndpointConfig, RawRiskLimits,
    };
    use crate::feature_flags::{FeatureFlagAuthorization, FeatureFlagValues, FeatureFlags};
    use crate::operational_mode::{OperationalMode, OperationalModeParseError};

    #[test]
    fn accepts_complete_valid_config_in_memory() {
        let config = BotConfig::validate(valid_raw_config(), FeatureFlagAuthorization::default())
            .expect("valid config should load in memory");

        assert_eq!(config.bot_id.as_str(), "bot-001");
        assert_eq!(config.operational_mode, OperationalMode::Simulation);
        assert_eq!(config.feature_flags, FeatureFlags::DEFAULT_SAFE);
        assert_eq!(config.risk_limits.max_position_size_micros, 100_000);
        assert_eq!(config.thresholds.imbalance_threshold_bps, 250);
        assert_eq!(
            config.endpoints.polymarket_clob_url,
            "https://clob.polymarket.com"
        );
        assert_eq!(config.bot_parameters.decision_window_size, 128);
    }

    #[test]
    fn rejects_incomplete_config() {
        let error = BotConfig::validate(
            RawBotConfig {
                bot_id: None,
                ..valid_raw_config()
            },
            FeatureFlagAuthorization::default(),
        )
        .expect_err("missing bot_id must fail");

        assert_eq!(error, ConfigError::Missing(ConfigField::BotId));
    }

    #[test]
    fn rejects_invalid_operational_mode() {
        let error = BotConfig::validate(
            RawBotConfig {
                operational_mode: Some("LIVE".to_owned()),
                ..valid_raw_config()
            },
            FeatureFlagAuthorization::default(),
        )
        .expect_err("invalid operational mode must fail");

        assert_eq!(
            error,
            ConfigError::OperationalMode(OperationalModeParseError::Invalid)
        );
    }

    #[test]
    fn rejects_out_of_limit_values() {
        let error = BotConfig::validate(
            RawBotConfig {
                risk_limits: Some(RawRiskLimits {
                    latency_limit_ms: Some(60_001),
                    ..valid_risk_limits()
                }),
                ..valid_raw_config()
            },
            FeatureFlagAuthorization::default(),
        )
        .expect_err("latency limit above range must fail");

        assert_eq!(error, ConfigError::OutOfRange(ConfigField::LatencyLimit));
    }

    #[test]
    fn rejects_zero_values() {
        let error = BotConfig::validate(
            RawBotConfig {
                thresholds: Some(RawDecisionThresholds {
                    delta_threshold_bps: Some(0),
                    ..valid_thresholds()
                }),
                ..valid_raw_config()
            },
            FeatureFlagAuthorization::default(),
        )
        .expect_err("zero threshold must fail");

        assert_eq!(error, ConfigError::NotPositive(ConfigField::DeltaThreshold));
    }

    #[test]
    fn applies_safe_defaults_when_flags_are_absent() {
        let config = BotConfig::validate(
            RawBotConfig {
                feature_flags: FeatureFlagValues::default(),
                ..valid_raw_config()
            },
            FeatureFlagAuthorization::default(),
        )
        .expect("absent flags should become safe defaults");

        assert_eq!(config.feature_flags, FeatureFlags::DEFAULT_SAFE);
    }

    #[test]
    fn rejects_incompatible_flags() {
        let error = BotConfig::validate(
            RawBotConfig {
                feature_flags: FeatureFlagValues {
                    enable_live_trading: Some(true),
                    enable_real_orders: None,
                    enable_auto_exit: None,
                },
                ..valid_raw_config()
            },
            FeatureFlagAuthorization {
                live_trading_authorized: true,
                ..FeatureFlagAuthorization::default()
            },
        )
        .expect_err("live trading flag in simulation must fail");

        assert!(matches!(error, ConfigError::FeatureFlags(_)));
    }

    #[test]
    fn rejects_invalid_endpoint_scheme() {
        let error = BotConfig::validate(
            RawBotConfig {
                endpoints: Some(RawEndpointConfig {
                    polymarket_clob_url: Some("http://clob.polymarket.com".to_owned()),
                    ..valid_endpoints()
                }),
                ..valid_raw_config()
            },
            FeatureFlagAuthorization::default(),
        )
        .expect_err("insecure clob endpoint must fail");

        assert_eq!(
            error,
            ConfigError::InvalidEndpointScheme(ConfigField::PolymarketClobUrl)
        );
    }

    fn valid_raw_config() -> RawBotConfig {
        RawBotConfig {
            bot_id: Some("bot-001".to_owned()),
            operational_mode: Some("SIMULATION".to_owned()),
            feature_flags: FeatureFlagValues::default(),
            risk_limits: Some(valid_risk_limits()),
            thresholds: Some(valid_thresholds()),
            endpoints: Some(valid_endpoints()),
            bot_parameters: Some(valid_bot_parameters()),
        }
    }

    fn valid_risk_limits() -> RawRiskLimits {
        RawRiskLimits {
            max_position_size_micros: Some(100_000),
            max_daily_loss_micros: Some(50_000),
            max_trades: Some(20),
            latency_limit_ms: Some(300),
        }
    }

    fn valid_thresholds() -> RawDecisionThresholds {
        RawDecisionThresholds {
            imbalance_threshold_bps: Some(250),
            delta_threshold_bps: Some(150),
            volatility_window_size: Some(64),
        }
    }

    fn valid_endpoints() -> RawEndpointConfig {
        RawEndpointConfig {
            binance_ws_url: Some("wss://stream.binance.com".to_owned()),
            polymarket_clob_url: Some("https://clob.polymarket.com".to_owned()),
            polymarket_ws_url: Some("wss://ws-subscriptions-clob.polymarket.com".to_owned()),
        }
    }

    fn valid_bot_parameters() -> RawBotParameters {
        RawBotParameters {
            market_refresh_interval_ms: Some(1_000),
            decision_window_size: Some(128),
        }
    }
}
