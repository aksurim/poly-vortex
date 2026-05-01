use crate::binance_ws_connection::BinanceWsStreamKind;
use core::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarketDataSource {
    BinanceWebSocket,
}

impl MarketDataSource {
    pub const BINANCE_WEBSOCKET: &'static str = "BINANCE_WEBSOCKET";

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::BinanceWebSocket => Self::BINANCE_WEBSOCKET,
        }
    }
}

impl fmt::Display for MarketDataSource {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NormalizedMarketDataKind {
    Trade,
    AggregateTrade,
    BestBidAsk,
}

impl NormalizedMarketDataKind {
    pub const TRADE: &'static str = "TRADE";
    pub const AGGREGATE_TRADE: &'static str = "AGGREGATE_TRADE";
    pub const BEST_BID_ASK: &'static str = "BEST_BID_ASK";

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Trade => Self::TRADE,
            Self::AggregateTrade => Self::AGGREGATE_TRADE,
            Self::BestBidAsk => Self::BEST_BID_ASK,
        }
    }
}

impl fmt::Display for NormalizedMarketDataKind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarketSide {
    Buy,
    Sell,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NormalizedMarketData {
    pub source: MarketDataSource,
    pub kind: NormalizedMarketDataKind,
    pub symbol: String,
    pub event_time_unix_ms: u64,
    pub received_at_unix_ms: u64,
    pub price_scaled: u64,
    pub volume_scaled: u64,
    pub side: MarketSide,
    pub sequence: Option<u64>,
}

impl NormalizedMarketData {
    pub fn validate(&self) -> Result<(), MarketDataNormalizationError> {
        if self.symbol.trim().is_empty() {
            return Err(MarketDataNormalizationError::MissingField {
                field: NormalizedMarketDataField::Symbol,
            });
        }

        if self.symbol != self.symbol.to_ascii_lowercase() {
            return Err(MarketDataNormalizationError::InvalidSymbol);
        }

        if self.event_time_unix_ms == 0 {
            return Err(MarketDataNormalizationError::MissingField {
                field: NormalizedMarketDataField::EventTimestamp,
            });
        }

        if self.received_at_unix_ms == 0 {
            return Err(MarketDataNormalizationError::MissingField {
                field: NormalizedMarketDataField::ReceivedTimestamp,
            });
        }

        if self.price_scaled == 0 {
            return Err(MarketDataNormalizationError::MissingField {
                field: NormalizedMarketDataField::Price,
            });
        }

        if self.volume_scaled == 0 {
            return Err(MarketDataNormalizationError::MissingField {
                field: NormalizedMarketDataField::Volume,
            });
        }

        if self.event_time_unix_ms > self.received_at_unix_ms {
            return Err(MarketDataNormalizationError::InconsistentTimestamp);
        }

        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MarketDataNormalizationPolicy {
    pub max_delay_ms: u64,
    pub reject_out_of_order: bool,
    pub reject_duplicate_sequence: bool,
}

impl MarketDataNormalizationPolicy {
    pub const DEFAULT_SAFE: Self = Self {
        max_delay_ms: 250,
        reject_out_of_order: true,
        reject_duplicate_sequence: true,
    };

    pub const fn validate(self) -> Result<(), MarketDataNormalizationError> {
        if self.max_delay_ms == 0 {
            return Err(MarketDataNormalizationError::InvalidPolicy);
        }

        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MarketDataCursor {
    pub last_event_time_unix_ms: u64,
    pub last_sequence: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NormalizedMarketDataDecision {
    Accept,
    DiscardAndLog,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NormalizedMarketDataField {
    Source,
    Kind,
    Symbol,
    EventTimestamp,
    ReceivedTimestamp,
    Price,
    Volume,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarketDataNormalizationError {
    MissingField { field: NormalizedMarketDataField },
    InvalidSymbol,
    InconsistentTimestamp,
    DelayedData,
    OutOfOrderData,
    DuplicateData,
    InvalidPolicy,
    StreamKindMismatch,
}

impl MarketDataNormalizationError {
    pub const fn should_discard_and_log(&self) -> bool {
        true
    }
}

impl fmt::Display for MarketDataNormalizationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingField { field } => {
                write!(
                    formatter,
                    "normalized market data field {field:?} is missing"
                )
            }
            Self::InvalidSymbol => formatter.write_str("normalized market data symbol is invalid"),
            Self::InconsistentTimestamp => {
                formatter.write_str("normalized market data timestamp is inconsistent")
            }
            Self::DelayedData => formatter.write_str("normalized market data is delayed"),
            Self::OutOfOrderData => formatter.write_str("normalized market data is out of order"),
            Self::DuplicateData => formatter.write_str("normalized market data is duplicated"),
            Self::InvalidPolicy => {
                formatter.write_str("market data normalization policy is invalid")
            }
            Self::StreamKindMismatch => {
                formatter.write_str("binance stream kind does not match normalized data kind")
            }
        }
    }
}

impl core::error::Error for MarketDataNormalizationError {}

pub fn normalized_kind_from_binance_stream(
    stream: BinanceWsStreamKind,
) -> NormalizedMarketDataKind {
    match stream {
        BinanceWsStreamKind::AggregateTrade => NormalizedMarketDataKind::AggregateTrade,
        BinanceWsStreamKind::Trade => NormalizedMarketDataKind::Trade,
        BinanceWsStreamKind::BookTicker => NormalizedMarketDataKind::BestBidAsk,
    }
}

pub fn validate_binance_normalized_data(
    stream: BinanceWsStreamKind,
    data: &NormalizedMarketData,
    policy: MarketDataNormalizationPolicy,
    cursor: Option<MarketDataCursor>,
) -> Result<NormalizedMarketDataDecision, MarketDataNormalizationError> {
    policy.validate()?;
    data.validate()?;

    if data.source != MarketDataSource::BinanceWebSocket {
        return Err(MarketDataNormalizationError::MissingField {
            field: NormalizedMarketDataField::Source,
        });
    }

    if data.kind != normalized_kind_from_binance_stream(stream) {
        return Err(MarketDataNormalizationError::StreamKindMismatch);
    }

    if data
        .received_at_unix_ms
        .saturating_sub(data.event_time_unix_ms)
        > policy.max_delay_ms
    {
        return Err(MarketDataNormalizationError::DelayedData);
    }

    if let Some(cursor) = cursor {
        if policy.reject_out_of_order && data.event_time_unix_ms < cursor.last_event_time_unix_ms {
            return Err(MarketDataNormalizationError::OutOfOrderData);
        }

        if policy.reject_duplicate_sequence
            && data.sequence.is_some()
            && data.sequence == cursor.last_sequence
        {
            return Err(MarketDataNormalizationError::DuplicateData);
        }
    }

    Ok(NormalizedMarketDataDecision::Accept)
}

pub fn decide_invalid_market_data(
    error: MarketDataNormalizationError,
) -> NormalizedMarketDataDecision {
    if error.should_discard_and_log() {
        NormalizedMarketDataDecision::DiscardAndLog
    } else {
        NormalizedMarketDataDecision::Accept
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn valid_trade() -> NormalizedMarketData {
        NormalizedMarketData {
            source: MarketDataSource::BinanceWebSocket,
            kind: NormalizedMarketDataKind::Trade,
            symbol: "btcusdt".to_string(),
            event_time_unix_ms: 1_776_000_000_000,
            received_at_unix_ms: 1_776_000_000_025,
            price_scaled: 64_500_000_000,
            volume_scaled: 25_000_000,
            side: MarketSide::Buy,
            sequence: Some(42),
        }
    }

    #[test]
    fn accepts_valid_normalized_binance_trade() {
        let data = valid_trade();

        assert_eq!(
            validate_binance_normalized_data(
                BinanceWsStreamKind::Trade,
                &data,
                MarketDataNormalizationPolicy::DEFAULT_SAFE,
                None,
            ),
            Ok(NormalizedMarketDataDecision::Accept)
        );
    }

    #[test]
    fn rejects_out_of_order_data() {
        let data = valid_trade();
        let cursor = MarketDataCursor {
            last_event_time_unix_ms: data.event_time_unix_ms + 1,
            last_sequence: Some(41),
        };

        let error = validate_binance_normalized_data(
            BinanceWsStreamKind::Trade,
            &data,
            MarketDataNormalizationPolicy::DEFAULT_SAFE,
            Some(cursor),
        )
        .unwrap_err();

        assert_eq!(error, MarketDataNormalizationError::OutOfOrderData);
        assert_eq!(
            decide_invalid_market_data(error),
            NormalizedMarketDataDecision::DiscardAndLog
        );
    }

    #[test]
    fn rejects_duplicate_sequence() {
        let data = valid_trade();
        let cursor = MarketDataCursor {
            last_event_time_unix_ms: data.event_time_unix_ms,
            last_sequence: data.sequence,
        };

        assert_eq!(
            validate_binance_normalized_data(
                BinanceWsStreamKind::Trade,
                &data,
                MarketDataNormalizationPolicy::DEFAULT_SAFE,
                Some(cursor),
            ),
            Err(MarketDataNormalizationError::DuplicateData)
        );
    }

    #[test]
    fn rejects_incomplete_data_without_timestamp() {
        let mut data = valid_trade();
        data.event_time_unix_ms = 0;

        assert_eq!(
            data.validate(),
            Err(MarketDataNormalizationError::MissingField {
                field: NormalizedMarketDataField::EventTimestamp,
            })
        );
    }

    #[test]
    fn rejects_incomplete_data_without_price() {
        let mut data = valid_trade();
        data.price_scaled = 0;

        assert_eq!(
            data.validate(),
            Err(MarketDataNormalizationError::MissingField {
                field: NormalizedMarketDataField::Price,
            })
        );
    }

    #[test]
    fn rejects_incomplete_data_without_volume() {
        let mut data = valid_trade();
        data.volume_scaled = 0;

        assert_eq!(
            data.validate(),
            Err(MarketDataNormalizationError::MissingField {
                field: NormalizedMarketDataField::Volume,
            })
        );
    }

    #[test]
    fn rejects_delayed_data() {
        let mut data = valid_trade();
        data.received_at_unix_ms = data.event_time_unix_ms + 1_000;

        assert_eq!(
            validate_binance_normalized_data(
                BinanceWsStreamKind::Trade,
                &data,
                MarketDataNormalizationPolicy::DEFAULT_SAFE,
                None,
            ),
            Err(MarketDataNormalizationError::DelayedData)
        );
    }

    #[test]
    fn rejects_stream_kind_mismatch() {
        let data = valid_trade();

        assert_eq!(
            validate_binance_normalized_data(
                BinanceWsStreamKind::BookTicker,
                &data,
                MarketDataNormalizationPolicy::DEFAULT_SAFE,
                None,
            ),
            Err(MarketDataNormalizationError::StreamKindMismatch)
        );
    }

    #[test]
    fn maps_binance_stream_kinds_to_normalized_kinds() {
        assert_eq!(
            normalized_kind_from_binance_stream(BinanceWsStreamKind::AggregateTrade),
            NormalizedMarketDataKind::AggregateTrade
        );
        assert_eq!(
            normalized_kind_from_binance_stream(BinanceWsStreamKind::Trade),
            NormalizedMarketDataKind::Trade
        );
        assert_eq!(
            normalized_kind_from_binance_stream(BinanceWsStreamKind::BookTicker),
            NormalizedMarketDataKind::BestBidAsk
        );
    }

    #[test]
    fn renders_canonical_source_and_kind_names() {
        assert_eq!(
            MarketDataSource::BinanceWebSocket.to_string(),
            "BINANCE_WEBSOCKET"
        );
        assert_eq!(NormalizedMarketDataKind::Trade.as_str(), "TRADE");
        assert_eq!(
            NormalizedMarketDataKind::AggregateTrade.to_string(),
            "AGGREGATE_TRADE"
        );
        assert_eq!(
            NormalizedMarketDataKind::BestBidAsk.as_str(),
            "BEST_BID_ASK"
        );
    }
}
