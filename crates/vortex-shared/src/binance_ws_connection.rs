use core::fmt;

pub const BINANCE_WS_PRIMARY_BASE: &str = "wss://stream.binance.com:9443";
pub const BINANCE_WS_SECONDARY_BASE: &str = "wss://stream.binance.com:443";
pub const BINANCE_WS_MARKET_DATA_BASE: &str = "wss://data-stream.binance.vision";
pub const BINANCE_WS_CONNECTION_MAX_AGE_HOURS: u8 = 24;
pub const BINANCE_WS_SERVER_PING_INTERVAL_SECONDS: u8 = 20;
pub const BINANCE_WS_PONG_DEADLINE_SECONDS: u8 = 60;
pub const BINANCE_WS_INCOMING_MESSAGE_LIMIT_PER_SECOND: u8 = 5;
pub const BINANCE_WS_MAX_STREAMS_PER_CONNECTION: u16 = 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinanceWsEndpoint {
    Primary,
    Secondary,
    MarketDataOnly,
}

impl BinanceWsEndpoint {
    pub const fn base_url(self) -> &'static str {
        match self {
            Self::Primary => BINANCE_WS_PRIMARY_BASE,
            Self::Secondary => BINANCE_WS_SECONDARY_BASE,
            Self::MarketDataOnly => BINANCE_WS_MARKET_DATA_BASE,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinanceWsStreamMode {
    Raw,
    Combined,
}

impl BinanceWsStreamMode {
    pub const fn path_prefix(self) -> &'static str {
        match self {
            Self::Raw => "/ws/",
            Self::Combined => "/stream?streams=",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinanceWsStreamKind {
    AggregateTrade,
    Trade,
    BookTicker,
}

impl BinanceWsStreamKind {
    pub const fn suffix(self) -> &'static str {
        match self {
            Self::AggregateTrade => "@aggTrade",
            Self::Trade => "@trade",
            Self::BookTicker => "@bookTicker",
        }
    }

    pub const fn expected_event_type(self) -> Option<&'static str> {
        match self {
            Self::AggregateTrade => Some("aggTrade"),
            Self::Trade => Some("trade"),
            Self::BookTicker => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BinanceWsStream {
    pub symbol: String,
    pub kind: BinanceWsStreamKind,
}

impl BinanceWsStream {
    pub fn validate(&self) -> Result<(), BinanceWsConnectionError> {
        if self.symbol.trim().is_empty() {
            return Err(BinanceWsConnectionError::MissingSymbol);
        }

        if self.symbol != self.symbol.to_ascii_lowercase() {
            return Err(BinanceWsConnectionError::SymbolMustBeLowercase);
        }

        if !self
            .symbol
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
        {
            return Err(BinanceWsConnectionError::InvalidSymbol);
        }

        Ok(())
    }

    pub fn stream_name(&self) -> Result<String, BinanceWsConnectionError> {
        self.validate()?;
        Ok(format!("{}{}", self.symbol, self.kind.suffix()))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BinanceWsConnectionSpec {
    pub endpoint: BinanceWsEndpoint,
    pub mode: BinanceWsStreamMode,
    pub streams: Vec<BinanceWsStream>,
    pub market_data_only: bool,
    pub reconnect_before_max_age: bool,
    pub respond_to_ping_with_payload: bool,
    pub incoming_message_limit_per_second: u8,
}

impl BinanceWsConnectionSpec {
    pub fn validate(&self) -> Result<(), BinanceWsConnectionError> {
        if self.streams.is_empty() {
            return Err(BinanceWsConnectionError::NoStreamsConfigured);
        }

        if self.streams.len() > usize::from(BINANCE_WS_MAX_STREAMS_PER_CONNECTION) {
            return Err(BinanceWsConnectionError::TooManyStreams);
        }

        for stream in &self.streams {
            stream.validate()?;
        }

        if self.endpoint == BinanceWsEndpoint::MarketDataOnly && !self.market_data_only {
            return Err(BinanceWsConnectionError::MarketDataEndpointRequiresReadOnly);
        }

        if !self.reconnect_before_max_age {
            return Err(BinanceWsConnectionError::ReconnectBeforeMaxAgeRequired);
        }

        if !self.respond_to_ping_with_payload {
            return Err(BinanceWsConnectionError::PongPayloadRequired);
        }

        if self.incoming_message_limit_per_second == 0
            || self.incoming_message_limit_per_second > BINANCE_WS_INCOMING_MESSAGE_LIMIT_PER_SECOND
        {
            return Err(BinanceWsConnectionError::IncomingMessageLimitExceeded);
        }

        Ok(())
    }

    pub fn connection_url(&self) -> Result<String, BinanceWsConnectionError> {
        self.validate()?;

        let stream_names = self
            .streams
            .iter()
            .map(BinanceWsStream::stream_name)
            .collect::<Result<Vec<_>, _>>()?;

        match self.mode {
            BinanceWsStreamMode::Raw => {
                if stream_names.len() != 1 {
                    return Err(BinanceWsConnectionError::RawModeRequiresSingleStream);
                }

                Ok(format!(
                    "{}{}{}",
                    self.endpoint.base_url(),
                    self.mode.path_prefix(),
                    stream_names[0]
                ))
            }
            BinanceWsStreamMode::Combined => Ok(format!(
                "{}{}{}",
                self.endpoint.base_url(),
                self.mode.path_prefix(),
                stream_names.join("/")
            )),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinanceWsObservationKind {
    Message,
    Disconnected,
    InvalidPayload,
    Delayed,
    ReconnectRequired,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinanceWsRecoveryAction {
    AcceptMessage,
    DropPayload,
    Reconnect,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BinanceWsMessageObservation {
    pub kind: BinanceWsObservationKind,
    pub stream: BinanceWsStreamKind,
    pub event_type: Option<String>,
    pub event_time_unix_ms: Option<u64>,
    pub received_at_unix_ms: u64,
    pub payload_present: bool,
    pub max_allowed_delay_ms: u64,
}

impl BinanceWsMessageObservation {
    pub fn validate(&self) -> Result<BinanceWsRecoveryAction, BinanceWsConnectionError> {
        if matches!(self.kind, BinanceWsObservationKind::Disconnected) {
            return Ok(BinanceWsRecoveryAction::Reconnect);
        }

        if matches!(self.kind, BinanceWsObservationKind::ReconnectRequired) {
            return Ok(BinanceWsRecoveryAction::Reconnect);
        }

        if self.received_at_unix_ms == 0 {
            return Err(BinanceWsConnectionError::MissingReceivedTimestamp);
        }

        if !self.payload_present || matches!(self.kind, BinanceWsObservationKind::InvalidPayload) {
            return Ok(BinanceWsRecoveryAction::DropPayload);
        }

        let event_time_unix_ms = self
            .event_time_unix_ms
            .ok_or(BinanceWsConnectionError::MissingEventTimestamp)?;

        if let Some(expected_event_type) = self.stream.expected_event_type() {
            if self.event_type.as_deref() != Some(expected_event_type) {
                return Ok(BinanceWsRecoveryAction::DropPayload);
            }
        }

        if self.max_allowed_delay_ms == 0 {
            return Err(BinanceWsConnectionError::InvalidDelayLimit);
        }

        if self.received_at_unix_ms.saturating_sub(event_time_unix_ms) > self.max_allowed_delay_ms
            || matches!(self.kind, BinanceWsObservationKind::Delayed)
        {
            return Ok(BinanceWsRecoveryAction::Reconnect);
        }

        Ok(BinanceWsRecoveryAction::AcceptMessage)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinanceWsConnectionError {
    NoStreamsConfigured,
    TooManyStreams,
    MissingSymbol,
    SymbolMustBeLowercase,
    InvalidSymbol,
    MarketDataEndpointRequiresReadOnly,
    ReconnectBeforeMaxAgeRequired,
    PongPayloadRequired,
    IncomingMessageLimitExceeded,
    RawModeRequiresSingleStream,
    MissingReceivedTimestamp,
    MissingEventTimestamp,
    InvalidDelayLimit,
}

impl BinanceWsConnectionError {
    pub const fn keeps_core_running(&self) -> bool {
        true
    }
}

impl fmt::Display for BinanceWsConnectionError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::NoStreamsConfigured => "binance websocket requires at least one stream",
            Self::TooManyStreams => "binance websocket stream count exceeds the official limit",
            Self::MissingSymbol => "binance websocket stream symbol is missing",
            Self::SymbolMustBeLowercase => "binance websocket stream symbol must be lowercase",
            Self::InvalidSymbol => "binance websocket stream symbol is invalid",
            Self::MarketDataEndpointRequiresReadOnly => {
                "binance market-data endpoint requires read-only market data mode"
            }
            Self::ReconnectBeforeMaxAgeRequired => {
                "binance websocket must reconnect before the 24 hour max age"
            }
            Self::PongPayloadRequired => {
                "binance websocket ping handling must pong with the ping payload"
            }
            Self::IncomingMessageLimitExceeded => {
                "binance websocket incoming message limit exceeds official policy"
            }
            Self::RawModeRequiresSingleStream => {
                "binance raw websocket mode requires exactly one stream"
            }
            Self::MissingReceivedTimestamp => {
                "binance websocket observation is missing received timestamp"
            }
            Self::MissingEventTimestamp => "binance websocket message is missing event timestamp",
            Self::InvalidDelayLimit => "binance websocket delay limit is invalid",
        };

        formatter.write_str(message)
    }
}

impl core::error::Error for BinanceWsConnectionError {}

pub fn default_safe_binance_ws_connection_spec(symbol: &str) -> BinanceWsConnectionSpec {
    BinanceWsConnectionSpec {
        endpoint: BinanceWsEndpoint::MarketDataOnly,
        mode: BinanceWsStreamMode::Combined,
        streams: vec![
            BinanceWsStream {
                symbol: symbol.to_string(),
                kind: BinanceWsStreamKind::AggregateTrade,
            },
            BinanceWsStream {
                symbol: symbol.to_string(),
                kind: BinanceWsStreamKind::BookTicker,
            },
        ],
        market_data_only: true,
        reconnect_before_max_age: true,
        respond_to_ping_with_payload: true,
        incoming_message_limit_per_second: BINANCE_WS_INCOMING_MESSAGE_LIMIT_PER_SECOND,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_default_market_data_only_combined_connection() {
        let spec = default_safe_binance_ws_connection_spec("btcusdt");

        assert_eq!(spec.validate(), Ok(()));
        assert_eq!(
            spec.connection_url(),
            Ok("wss://data-stream.binance.vision/stream?streams=btcusdt@aggTrade/btcusdt@bookTicker"
                .to_string())
        );
    }

    #[test]
    fn accepts_raw_single_stream_connection() {
        let spec = BinanceWsConnectionSpec {
            endpoint: BinanceWsEndpoint::Primary,
            mode: BinanceWsStreamMode::Raw,
            streams: vec![BinanceWsStream {
                symbol: "ethusdt".to_string(),
                kind: BinanceWsStreamKind::Trade,
            }],
            market_data_only: true,
            reconnect_before_max_age: true,
            respond_to_ping_with_payload: true,
            incoming_message_limit_per_second: 5,
        };

        assert_eq!(
            spec.connection_url(),
            Ok("wss://stream.binance.com:9443/ws/ethusdt@trade".to_string())
        );
    }

    #[test]
    fn rejects_uppercase_symbol() {
        let stream = BinanceWsStream {
            symbol: "BTCUSDT".to_string(),
            kind: BinanceWsStreamKind::AggregateTrade,
        };

        assert_eq!(
            stream.validate(),
            Err(BinanceWsConnectionError::SymbolMustBeLowercase)
        );
    }

    #[test]
    fn rejects_raw_mode_with_multiple_streams() {
        let mut spec = default_safe_binance_ws_connection_spec("btcusdt");
        spec.mode = BinanceWsStreamMode::Raw;

        assert_eq!(
            spec.connection_url(),
            Err(BinanceWsConnectionError::RawModeRequiresSingleStream)
        );
    }

    #[test]
    fn rejects_missing_reconnect_policy() {
        let mut spec = default_safe_binance_ws_connection_spec("btcusdt");
        spec.reconnect_before_max_age = false;

        let error = spec.validate().unwrap_err();

        assert_eq!(
            error,
            BinanceWsConnectionError::ReconnectBeforeMaxAgeRequired
        );
        assert!(error.keeps_core_running());
    }

    #[test]
    fn rejects_missing_pong_payload_policy() {
        let mut spec = default_safe_binance_ws_connection_spec("btcusdt");
        spec.respond_to_ping_with_payload = false;

        assert_eq!(
            spec.validate(),
            Err(BinanceWsConnectionError::PongPayloadRequired)
        );
    }

    #[test]
    fn rejects_incoming_message_limit_above_official_limit() {
        let mut spec = default_safe_binance_ws_connection_spec("btcusdt");
        spec.incoming_message_limit_per_second = 6;

        assert_eq!(
            spec.validate(),
            Err(BinanceWsConnectionError::IncomingMessageLimitExceeded)
        );
    }

    #[test]
    fn accepts_valid_stream_message_observation() {
        let observation = BinanceWsMessageObservation {
            kind: BinanceWsObservationKind::Message,
            stream: BinanceWsStreamKind::AggregateTrade,
            event_type: Some("aggTrade".to_string()),
            event_time_unix_ms: Some(1_776_000_000_000),
            received_at_unix_ms: 1_776_000_000_050,
            payload_present: true,
            max_allowed_delay_ms: 250,
        };

        assert_eq!(
            observation.validate(),
            Ok(BinanceWsRecoveryAction::AcceptMessage)
        );
    }

    #[test]
    fn drops_invalid_payload_without_crashing_core() {
        let observation = BinanceWsMessageObservation {
            kind: BinanceWsObservationKind::InvalidPayload,
            stream: BinanceWsStreamKind::Trade,
            event_type: None,
            event_time_unix_ms: None,
            received_at_unix_ms: 1_776_000_000_050,
            payload_present: false,
            max_allowed_delay_ms: 250,
        };

        assert_eq!(
            observation.validate(),
            Ok(BinanceWsRecoveryAction::DropPayload)
        );
    }

    #[test]
    fn reconnects_on_disconnect() {
        let observation = BinanceWsMessageObservation {
            kind: BinanceWsObservationKind::Disconnected,
            stream: BinanceWsStreamKind::BookTicker,
            event_type: None,
            event_time_unix_ms: None,
            received_at_unix_ms: 0,
            payload_present: false,
            max_allowed_delay_ms: 250,
        };

        assert_eq!(
            observation.validate(),
            Ok(BinanceWsRecoveryAction::Reconnect)
        );
    }

    #[test]
    fn reconnects_on_delayed_payload() {
        let observation = BinanceWsMessageObservation {
            kind: BinanceWsObservationKind::Message,
            stream: BinanceWsStreamKind::AggregateTrade,
            event_type: Some("aggTrade".to_string()),
            event_time_unix_ms: Some(1_776_000_000_000),
            received_at_unix_ms: 1_776_000_001_000,
            payload_present: true,
            max_allowed_delay_ms: 250,
        };

        assert_eq!(
            observation.validate(),
            Ok(BinanceWsRecoveryAction::Reconnect)
        );
    }

    #[test]
    fn drops_unexpected_event_type() {
        let observation = BinanceWsMessageObservation {
            kind: BinanceWsObservationKind::Message,
            stream: BinanceWsStreamKind::Trade,
            event_type: Some("aggTrade".to_string()),
            event_time_unix_ms: Some(1_776_000_000_000),
            received_at_unix_ms: 1_776_000_000_050,
            payload_present: true,
            max_allowed_delay_ms: 250,
        };

        assert_eq!(
            observation.validate(),
            Ok(BinanceWsRecoveryAction::DropPayload)
        );
    }
}
